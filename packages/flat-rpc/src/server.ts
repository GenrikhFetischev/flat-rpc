export interface CallContext<State = unknown> {
  readonly id: number;
  readonly route: string;
  readonly signal: AbortSignal;
  readonly deadline: number;
  readonly connection: unknown;
  readonly state: State;
}
