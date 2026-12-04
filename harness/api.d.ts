export interface RenderOptions {
  page: string;
  out?: string;
  data?: string;
  aspect?: string;
  final?: boolean;
  cwd?: string;
  env?: Record<string, string>;
}

export interface RenderResult {
  ok: boolean;
  verb: string;
  page?: string;
  out?: string;
  exitCode: number;
  reason: string | null;
  durationSec: number;
  frames?: number;
  warnings: string[];
  next?: string;
}

export interface ExecResult {
  code: number;
  stdout: string;
  stderr: string;
}

export function renderArgv(options: RenderOptions): string[];
export function execVawe(argv: string[], options: { cwd: string; env: Record<string, string> }): Promise<ExecResult>;
export function render(options: RenderOptions, hooks?: { exec?: typeof execVawe }): Promise<RenderResult>;
