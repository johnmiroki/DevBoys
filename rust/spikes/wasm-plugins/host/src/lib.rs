//! A native host for DevBoys tool plugins: WebAssembly components of the `devboys:plugin/tool-plugin`
//! world, run by wasmtime with no filesystem, environment or network access.

pub mod cli;
pub mod view;

use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::{Context, Result};
use serde_json::Value;
use wasmtime::component::{Component, HasSelf, Linker, Resource, ResourceTable};
use wasmtime::{Config, Engine, Store, StoreLimits, StoreLimitsBuilder};
use wasmtime_wasi::p2::pipe::MemoryOutputPipe;
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};

wasmtime::component::bindgen!({
    world: "tool-plugin",
    path: "../wit",
    with: { "devboys:plugin/files.input-file": InputFile },
});

pub use exports::devboys::plugin::tool::{
    CliCommand, CliOption, CliOutput, CliResult, Detector, OptionType, ToolError, ToolInfo,
};

/// A file the host grants to one call. The guest reads it through its handle and never sees the path.
pub struct InputFile {
    name: String,
    source: FileSource,
}

enum FileSource {
    Disk(File),
    Memory(Vec<u8>),
}

impl InputFile {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).with_context(|| format!("cannot open '{}'", path.display()))?;
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        Ok(InputFile { name, source: FileSource::Disk(file) })
    }

    pub fn from_bytes(name: &str, bytes: Vec<u8>) -> Self {
        InputFile { name: name.to_owned(), source: FileSource::Memory(bytes) }
    }

    fn size(&self) -> u64 {
        match &self.source {
            FileSource::Disk(file) => file.metadata().map(|m| m.len()).unwrap_or(0),
            FileSource::Memory(bytes) => bytes.len() as u64,
        }
    }

    fn read(&self, offset: u64, length: u32) -> Result<Vec<u8>, String> {
        let length = length.min(MAX_READ);
        match &self.source {
            FileSource::Disk(file) => {
                let mut buffer = vec![0; length as usize];
                let read = file.read_at(&mut buffer, offset).map_err(|e| e.to_string())?;
                buffer.truncate(read);
                Ok(buffer)
            }
            FileSource::Memory(bytes) => {
                let start = (offset as usize).min(bytes.len());
                let end = start.saturating_add(length as usize).min(bytes.len());
                Ok(bytes[start..end].to_vec())
            }
        }
    }
}

pub struct State {
    wasi: WasiCtx,
    table: ResourceTable,
    limits: StoreLimits,
}

impl WasiView for State {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView { ctx: &mut self.wasi, table: &mut self.table }
    }
}

impl devboys::plugin::files::Host for State {}

impl devboys::plugin::files::HostInputFile for State {
    fn name(&mut self, file: Resource<InputFile>) -> String {
        self.table.get(&file).map(|f| f.name.clone()).unwrap_or_default()
    }

    fn size(&mut self, file: Resource<InputFile>) -> u64 {
        self.table.get(&file).map(InputFile::size).unwrap_or(0)
    }

    fn read(&mut self, file: Resource<InputFile>, offset: u64, length: u32) -> Result<Vec<u8>, String> {
        self.table.get(&file).map_err(|e| e.to_string())?.read(offset, length)
    }

    fn drop(&mut self, file: Resource<InputFile>) -> wasmtime::Result<()> {
        self.table.delete(file)?;
        Ok(())
    }
}

/// How long one call may run before the host interrupts it, and how much memory a plugin may grow to.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(30);
pub const MEMORY_LIMIT: usize = 1 << 30;
const EPOCH_TICK: Duration = Duration::from_millis(10);
/// The host allocates the buffer of a `read`, outside the plugin's memory limit, so it bounds its size.
const MAX_READ: u32 = 16 << 20;

pub struct PluginHost {
    engine: Engine,
    linker: Linker<State>,
    ticker_stop: Arc<AtomicBool>,
    timeout_ticks: u64,
    memory_limit: usize,
}

impl Drop for PluginHost {
    fn drop(&mut self) {
        self.ticker_stop.store(true, Ordering::Relaxed);
    }
}

pub struct LoadedPlugin {
    pub path: PathBuf,
    pub size: u64,
    pub component: Component,
}

impl PluginHost {
    pub fn new() -> Result<Self> {
        Self::with_limits(CALL_TIMEOUT, MEMORY_LIMIT)
    }

    pub fn with_limits(timeout: Duration, memory_limit: usize) -> Result<Self> {
        let mut config = Config::new();
        config.epoch_interruption(true);
        let engine = Engine::new(&config)?;
        let mut linker = Linker::new(&engine);
        wasmtime_wasi::p2::add_to_linker_sync(&mut linker)?;
        ToolPlugin::add_to_linker::<State, HasSelf<State>>(&mut linker, |state| state)?;

        let ticker_stop = Arc::new(AtomicBool::new(false));
        let (ticker_engine, stop) = (engine.clone(), ticker_stop.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(EPOCH_TICK);
                ticker_engine.increment_epoch();
            }
        });
        let timeout_ticks = (timeout.as_millis() / EPOCH_TICK.as_millis()).max(1) as u64;
        Ok(PluginHost { engine, linker, ticker_stop, timeout_ticks, memory_limit })
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    pub fn compile(&self, wasm: &[u8]) -> Result<Component> {
        Ok(Component::new(&self.engine, wasm)?)
    }

    /// Loads every `.wasm` file of `directory`, sorted by name.
    pub fn load_dir(&self, directory: &Path) -> Result<Vec<LoadedPlugin>> {
        let mut paths: Vec<_> = std::fs::read_dir(directory)
            .with_context(|| format!("cannot read '{}'", directory.display()))?
            .map(|entry| entry.map(|e| e.path()))
            .collect::<std::io::Result<_>>()?;
        paths.retain(|path| path.extension().is_some_and(|e| e == "wasm"));
        paths.sort();
        paths
            .into_iter()
            .map(|path| {
                let wasm = std::fs::read(&path)?;
                let component = self.compile(&wasm).with_context(|| format!("cannot compile '{}'", path.display()))?;
                Ok(LoadedPlugin { size: wasm.len() as u64, path, component })
            })
            .collect()
    }

    /// A fresh instance with no preopened directories, no environment, no arguments, no network and
    /// no inherited stdio. Its stderr is captured, so a panic message reaches the host.
    pub fn instantiate(&self, component: &Component) -> Result<PluginInstance> {
        let stderr = MemoryOutputPipe::new(64 * 1024);
        let wasi = WasiCtx::builder()
            .stderr(stderr.clone())
            .allow_tcp(false)
            .allow_udp(false)
            .allow_ip_name_lookup(false)
            .build();
        let limits = StoreLimitsBuilder::new().memory_size(self.memory_limit).build();
        let mut store = Store::new(&self.engine, State { wasi, table: ResourceTable::new(), limits });
        store.limiter(|state| &mut state.limits);
        store.set_epoch_deadline(self.timeout_ticks);
        let bindings = ToolPlugin::instantiate(&mut store, component, &self.linker)?;
        Ok(PluginInstance { store, bindings, stderr, timeout_ticks: self.timeout_ticks })
    }
}

/// One instantiated plugin. Linear memory survives between calls; after a trap the instance is
/// unusable and must be created again.
pub struct PluginInstance {
    store: Store<State>,
    bindings: ToolPlugin,
    stderr: MemoryOutputPipe,
    timeout_ticks: u64,
}

impl PluginInstance {
    pub fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.stderr.contents()).into_owned()
    }

    fn arm_deadline(&mut self) {
        self.store.set_epoch_deadline(self.timeout_ticks);
    }

    fn push_files(&mut self, files: Vec<InputFile>) -> Result<Vec<Resource<InputFile>>> {
        files
            .into_iter()
            .map(|file| Ok(self.store.data_mut().table.push(file)?))
            .collect()
    }

    pub fn info(&mut self) -> Result<ToolInfo> {
        self.arm_deadline();
        Ok(self.bindings.devboys_plugin_tool().call_info(&mut self.store)?)
    }

    pub fn strings(&mut self, locale: &str) -> Result<Option<String>> {
        self.arm_deadline();
        Ok(self.bindings.devboys_plugin_tool().call_strings(&mut self.store, locale)?)
    }

    pub fn view(&mut self) -> Result<String> {
        self.arm_deadline();
        Ok(self.bindings.devboys_plugin_tool().call_view(&mut self.store)?)
    }

    /// The outer error is a trap, timeout or host failure; the inner one is the tool's own error.
    pub fn invoke(&mut self, op: &str, payload: &Value, files: Vec<InputFile>) -> Result<Result<Value, ToolError>> {
        let payload = payload.to_string();
        Ok(self.invoke_raw(op, &payload, files)?.map(|json| serde_json::from_str(&json).expect("plugin returned JSON")))
    }

    pub fn invoke_raw(&mut self, op: &str, payload: &str, files: Vec<InputFile>) -> Result<Result<String, ToolError>> {
        let files = self.push_files(files)?;
        self.arm_deadline();
        Ok(self.bindings.devboys_plugin_tool().call_invoke(&mut self.store, op, payload, &files)?)
    }

    pub fn cli_commands(&mut self) -> Result<Vec<CliCommand>> {
        self.arm_deadline();
        Ok(self.bindings.devboys_plugin_tool().call_cli_commands(&mut self.store)?)
    }

    pub fn run_cli(&mut self, command: &str, args: &Value, files: Vec<InputFile>) -> Result<CliResult> {
        let files = self.push_files(files)?;
        self.arm_deadline();
        Ok(self.bindings
            .devboys_plugin_tool()
            .call_run_cli(&mut self.store, command, &args.to_string(), &files)?)
    }

    pub fn detectors(&mut self) -> Result<Vec<Detector>> {
        self.arm_deadline();
        Ok(self.bindings.devboys_plugin_tool().call_detectors(&mut self.store)?)
    }

    pub fn detect(&mut self, data_type: &str, text: &str) -> Result<bool> {
        self.arm_deadline();
        Ok(self.bindings.devboys_plugin_tool().call_detect(&mut self.store, data_type, text)?)
    }
}
