import * as flatbuffers from 'flatbuffers';
export declare class Note implements flatbuffers.IUnpackableObject<NoteT> {
    bb: flatbuffers.ByteBuffer | null;
    bb_pos: number;
    __init(i: number, bb: flatbuffers.ByteBuffer): Note;
    static getRootAsNote(bb: flatbuffers.ByteBuffer, obj?: Note): Note;
    static getSizePrefixedRootAsNote(bb: flatbuffers.ByteBuffer, obj?: Note): Note;
    key(): string | null;
    key(optionalEncoding: flatbuffers.Encoding): string | Uint8Array | null;
    text(): string | null;
    text(optionalEncoding: flatbuffers.Encoding): string | Uint8Array | null;
    static startNote(builder: flatbuffers.Builder): void;
    static addKey(builder: flatbuffers.Builder, keyOffset: flatbuffers.Offset): void;
    static addText(builder: flatbuffers.Builder, textOffset: flatbuffers.Offset): void;
    static endNote(builder: flatbuffers.Builder): flatbuffers.Offset;
    static createNote(builder: flatbuffers.Builder, keyOffset: flatbuffers.Offset, textOffset: flatbuffers.Offset): flatbuffers.Offset;
    serialize(): Uint8Array;
    static deserialize(buffer: Uint8Array): Note;
    unpack(): NoteT;
    unpackTo(_o: NoteT): void;
}
export declare class NoteT implements flatbuffers.IGeneratedObject {
    key: string | Uint8Array | null;
    text: string | Uint8Array | null;
    constructor(key?: string | Uint8Array | null, text?: string | Uint8Array | null);
    pack(builder: flatbuffers.Builder): flatbuffers.Offset;
}
