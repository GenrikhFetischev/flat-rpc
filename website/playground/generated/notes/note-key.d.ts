import * as flatbuffers from 'flatbuffers';
export declare class NoteKey implements flatbuffers.IUnpackableObject<NoteKeyT> {
    bb: flatbuffers.ByteBuffer | null;
    bb_pos: number;
    __init(i: number, bb: flatbuffers.ByteBuffer): NoteKey;
    static getRootAsNoteKey(bb: flatbuffers.ByteBuffer, obj?: NoteKey): NoteKey;
    static getSizePrefixedRootAsNoteKey(bb: flatbuffers.ByteBuffer, obj?: NoteKey): NoteKey;
    key(): string | null;
    key(optionalEncoding: flatbuffers.Encoding): string | Uint8Array | null;
    static startNoteKey(builder: flatbuffers.Builder): void;
    static addKey(builder: flatbuffers.Builder, keyOffset: flatbuffers.Offset): void;
    static endNoteKey(builder: flatbuffers.Builder): flatbuffers.Offset;
    static createNoteKey(builder: flatbuffers.Builder, keyOffset: flatbuffers.Offset): flatbuffers.Offset;
    serialize(): Uint8Array;
    static deserialize(buffer: Uint8Array): NoteKey;
    unpack(): NoteKeyT;
    unpackTo(_o: NoteKeyT): void;
}
export declare class NoteKeyT implements flatbuffers.IGeneratedObject {
    key: string | Uint8Array | null;
    constructor(key?: string | Uint8Array | null);
    pack(builder: flatbuffers.Builder): flatbuffers.Offset;
}
