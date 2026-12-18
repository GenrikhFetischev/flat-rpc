import type * as fb0 from "./notes.js";
type Plain<T> = T extends Uint8Array ? string : T extends (infer Item)[] ? Plain<Item>[] : T extends object ? {
    [K in keyof T as K extends "pack" ? never : K]: Plain<T[K]>;
} : T;
export interface Input_fb0_Note {
    key?: Plain<fb0.NoteT["key"]>;
    text?: Plain<fb0.NoteT["text"]>;
}
export interface Output_fb0_Note {
    key: Plain<fb0.NoteT["key"]>;
    text: Plain<fb0.NoteT["text"]>;
}
export interface Input_fb0_NoteKey {
    key?: Plain<fb0.NoteKeyT["key"]>;
}
export interface Output_fb0_NoteKey {
    key: Plain<fb0.NoteKeyT["key"]>;
}
export interface Input_fb0_NoteStatus {
    exists?: Plain<fb0.NoteStatusT["exists"]>;
}
export interface Output_fb0_NoteStatus {
    exists: Plain<fb0.NoteStatusT["exists"]>;
}
export {};
