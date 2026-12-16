import { useEffect, useRef, useState } from 'react';
import { errorMessage, invokeTool } from '../api';

export interface OperationState<Response> {
  data: Response | undefined;
  error: string | undefined;
  busy: boolean;
}

/**
 * Runs a tool operation whenever `request` changes (compared by value), debounced, and keeps only the
 * latest response, like the original tools that cancel the previous work when an input changes.
 * Pass `null` as the request to skip running.
 */
export function useToolOperation<Request, Response>(
  toolId: string,
  op: string,
  request: Request | null,
  debounceMs = 100,
): OperationState<Response> {
  const [state, setState] = useState<OperationState<Response>>({ data: undefined, error: undefined, busy: false });
  const sequence = useRef(0);
  const key = request === null ? null : JSON.stringify(request);

  useEffect(() => {
    if (key === null) {
      sequence.current++;
      setState({ data: undefined, error: undefined, busy: false });
      return;
    }
    const current = ++sequence.current;
    setState((previous) => ({ ...previous, busy: true }));
    const timer = window.setTimeout(() => {
      invokeTool<Response>(toolId, op, JSON.parse(key))
        .then((data) => {
          if (current === sequence.current) setState({ data, error: undefined, busy: false });
        })
        .catch((error: unknown) => {
          if (current === sequence.current) setState({ data: undefined, error: errorMessage(error), busy: false });
        });
    }, debounceMs);
    return () => window.clearTimeout(timer);
  }, [toolId, op, key, debounceMs]);

  return state;
}
