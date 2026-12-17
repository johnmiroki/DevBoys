import { useTranslation } from 'react-i18next';
import { DataGrid, InfoBar, Stack, TextInput, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { translateMessage, type Message } from './message';

interface Subnet {
  version: number;
  address: string;
  network: string;
  networkAddress: string;
  prefixLength: number;
  netmask: string;
  wildcard: string;
  broadcast: string | null;
  lastAddress: string;
  firstHost: string;
  lastHost: string;
  addressCount: string;
  hostCount: string;
  expanded: string | null;
}

interface CalculateRequest {
  input: string;
  member: string;
  splitPrefix: number | null;
}

interface CalculateResponse {
  subnet: Subnet | null;
  contains: boolean | null;
  split: { count: string; subnets: string[] } | null;
  error: Message | null;
}

export default function SubnetCalculator({ toolId }: ToolPageProps) {
  const { t } = useTranslation('SubnetCalculator');
  const [input, setInput] = useToolSetting(toolId, 'input', '192.168.1.10/24');
  const [member, setMember] = useToolSetting(toolId, 'member', '');
  const [splitPrefix, setSplitPrefix] = useToolSetting(toolId, 'splitPrefix', '');
  const prefix = /^\d{1,3}$/.test(splitPrefix.trim()) ? Math.min(Number(splitPrefix), 255) : null;
  const result = useToolOperation<CalculateRequest, CalculateResponse>(toolId, 'calculate', { input, member, splitPrefix: prefix });
  const subnet = result.data?.subnet;
  const error = result.data?.error ? translateMessage(t, result.data.error) : result.error;
  const contains = result.data?.contains;
  const split = result.data?.split;

  const fields: [string, string | null | undefined][] = [
    ['Network', subnet?.network],
    ['Expanded', subnet?.expanded],
    ['Netmask', subnet && `${subnet.netmask} (/${subnet.prefixLength})`],
    ['Wildcard', subnet?.wildcard],
    ['Broadcast', subnet ? (subnet.broadcast ?? null) : ''],
    ['LastAddress', subnet && subnet.broadcast === null ? subnet.lastAddress : null],
    ['FirstHost', subnet?.firstHost],
    ['LastHost', subnet?.lastHost],
    ['AddressCount', subnet?.addressCount],
    ['HostCount', subnet?.hostCount],
  ];

  return (
    <Stack gap={16}>
      <Stack gap={8}>
        <TextInput title={t('Input')} placeholder="192.168.1.10/24, 10.0.0.1 255.0.0.0, 2001:db8::/48" value={input} onChange={setInput} monospace />
        <TextInput title={t('Member')} placeholder="192.168.1.77" value={member} onChange={setMember} monospace />
        <TextInput title={t('SplitPrefix')} placeholder="26" value={splitPrefix} onChange={setSplitPrefix} monospace />
      </Stack>
      {error && <InfoBar severity="warning" title={error} />}
      {contains != null && (
        <InfoBar severity={contains ? 'success' : 'informational'} title={contains ? t('Contained') : t('NotContained')} />
      )}
      <Stack gap={8}>
        {fields
          .filter(([, value]) => value !== null)
          .map(([title, value]) => (
            <TextInput key={title} title={t(title)} value={value ?? ''} readOnly copyable monospace />
          ))}
      </Stack>
      {split && (
        <DataGrid title={`${t('Subnets')} (${split.count})`} columns={[t('Subnet')]} rows={split.subnets.map((value) => [value])} />
      )}
    </Stack>
  );
}
