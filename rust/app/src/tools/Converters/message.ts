import { formatString } from '../../kit';

/** A message from a converter operation: a resource key of the tool's namespace, or text to show as is. */
export type Message = { kind: 'key'; key: string; args?: Message[] } | { kind: 'text'; text: string };

export function translateMessage(t: (key: string) => string, message: Message): string {
  if (message.kind === 'text') return message.text;
  return formatString(t(message.key), ...(message.args ?? []).map((arg) => translateMessage(t, arg)));
}
