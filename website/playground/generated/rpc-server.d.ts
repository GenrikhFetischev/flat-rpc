import type { CallContext } from "flat-rpc/server";
import type { Input_fb0_Note } from "./rpc-contracts.js";
import type { Input_fb0_NoteStatus } from "./rpc-contracts.js";
import type { Output_fb0_NoteKey } from "./rpc-contracts.js";
export interface NotesHandler<State = unknown> {
    exists(request: Output_fb0_NoteKey, context: CallContext<State>): Input_fb0_NoteStatus | Promise<Input_fb0_NoteStatus>;
    get(request: Output_fb0_NoteKey, context: CallContext<State>): Input_fb0_Note | Promise<Input_fb0_Note>;
}
export declare const NotesService: {
    readonly name: "notes.Notes";
    readonly methods: {
        readonly exists: {
            readonly route: "notes.Notes.Exists";
            readonly decode: (bytes: Uint8Array) => Output_fb0_NoteKey;
            readonly encode: (value: Input_fb0_NoteStatus) => Uint8Array;
        };
        readonly get: {
            readonly route: "notes.Notes.Get";
            readonly decode: (bytes: Uint8Array) => Output_fb0_NoteKey;
            readonly encode: (value: Input_fb0_Note) => Uint8Array;
        };
    };
};
