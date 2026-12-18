export type CallOptions = {
    signal?: AbortSignal;
    timeoutMs?: number;
};
export type Unary = (route: string, data: Uint8Array, options?: CallOptions) => Promise<Uint8Array>;
export type Interceptor = (next: Unary) => Unary;
export type Result<T> = {
    ok: true;
    value: T;
} | {
    ok: false;
    error: unknown;
};
import type { Input_fb0_NoteKey } from "./rpc-contracts.js";
import type { Output_fb0_Note } from "./rpc-contracts.js";
import type { Output_fb0_NoteStatus } from "./rpc-contracts.js";
export declare function createNotesClient(call: Unary, interceptors?: readonly Interceptor[]): {
    exists(request: Input_fb0_NoteKey, options?: CallOptions): Promise<Output_fb0_NoteStatus>;
    get(request: Input_fb0_NoteKey, options?: CallOptions): Promise<Output_fb0_Note>;
};
export declare function createClient(call: Unary, interceptors?: readonly Interceptor[]): {
    notes: {
        exists(request: Input_fb0_NoteKey, options?: CallOptions): Promise<Output_fb0_NoteStatus>;
        get(request: Input_fb0_NoteKey, options?: CallOptions): Promise<Output_fb0_Note>;
    };
    safe: {
        notes: {
            exists: (request: Input_fb0_NoteKey, options?: CallOptions) => Promise<Result<Output_fb0_NoteStatus>>;
            get: (request: Input_fb0_NoteKey, options?: CallOptions) => Promise<Result<Output_fb0_Note>>;
        };
    };
};
