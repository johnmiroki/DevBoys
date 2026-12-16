import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { loadRegistry, type GroupInfo, type Registry, type ToolInfo } from '../api';

interface RegistryContextValue extends Registry {
  tool: (id: string) => ToolInfo | undefined;
}

const RegistryContext = createContext<RegistryContextValue | null>(null);

export function RegistryProvider({ children }: { children: ReactNode }) {
  const [registry, setRegistry] = useState<Registry | null>(null);
  const [error, setError] = useState<string>();

  useEffect(() => {
    loadRegistry().then(setRegistry).catch((reason: unknown) => setError(String(reason)));
  }, []);

  const value = useMemo(
    () => (registry ? { ...registry, tool: (id: string) => registry.tools.find((tool) => tool.id === id) } : null),
    [registry],
  );

  if (error) return <div className="fatal-error">{error}</div>;
  if (!value) return null;
  return <RegistryContext.Provider value={value}>{children}</RegistryContext.Provider>;
}

export function useRegistry(): RegistryContextValue {
  const context = useContext(RegistryContext);
  if (!context) throw new Error('useRegistry must be used inside RegistryProvider');
  return context;
}

/** Localized display texts of tools and groups, read from each one's resource namespace. */
export function useDisplayTexts() {
  const { t } = useTranslation();
  return useMemo(
    () => ({
      shortTitle: (tool: ToolInfo) => t('ShortDisplayTitle', { ns: tool.strings }),
      longTitle: (tool: ToolInfo) => t('LongDisplayTitle', { ns: tool.strings, defaultValue: t('ShortDisplayTitle', { ns: tool.strings }) }),
      description: (tool: ToolInfo) => t('Description', { ns: tool.strings, defaultValue: '' }),
      keywords: (tool: ToolInfo) => t('SearchKeywords', { ns: tool.strings, defaultValue: '' }),
      groupTitle: (group: GroupInfo) => t('DisplayTitle', { ns: group.strings }),
    }),
    [t],
  );
}

export function useSortedTools(filter?: (tool: ToolInfo) => boolean): ToolInfo[] {
  const { tools } = useRegistry();
  const { shortTitle } = useDisplayTexts();
  return useMemo(
    () => tools.filter((tool) => !filter || filter(tool)).sort((a, b) => shortTitle(a).localeCompare(shortTitle(b))),
    [tools, filter, shortTitle],
  );
}

export function useToolSearch(query: string): ToolInfo[] {
  const { tools } = useRegistry();
  const texts = useDisplayTexts();
  return useMemo(() => {
    const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
    if (terms.length === 0) return [];
    return tools
      .map((tool) => {
        const title = `${texts.shortTitle(tool)} ${texts.longTitle(tool)}`.toLowerCase();
        const haystack = `${title} ${texts.description(tool)} ${texts.keywords(tool)} ${tool.id}`.toLowerCase();
        if (!terms.every((term) => haystack.includes(term))) return null;
        const score = terms.filter((term) => title.includes(term)).length;
        return { tool, score };
      })
      .filter((match): match is { tool: ToolInfo; score: number } => match !== null)
      .sort((a, b) => b.score - a.score || texts.shortTitle(a.tool).localeCompare(texts.shortTitle(b.tool)))
      .map((match) => match.tool);
  }, [query, tools, texts]);
}
