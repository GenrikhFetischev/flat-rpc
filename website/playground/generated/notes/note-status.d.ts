import * as flatbuffers from 'flatbuffers';
export declare class NoteStatus implements flatbuffers.IUnpackableObject<NoteStatusT> {
    bb: flatbuffers.ByteBuffer | null;
    bb_pos: number;
    __init(i: number, bb: flatbuffers.ByteBuffer): NoteStatus;
    static getRootAsNoteStatus(bb: flatbuffers.ByteBuffer, obj?: NoteStatus): NoteStatus;
    static getSizePrefixedRootAsNoteStatus(bb: flatbuffers.ByteBuffer, obj?: NoteStatus): NoteStatus;
    exists(): boolean;
    static startNoteStatus(builder: flatbuffers.Builder): void;
    static addExists(builder: flatbuffers.Builder, exists: boolean): void;
    static endNoteStatus(builder: flatbuffers.Builder): flatbuffers.Offset;
    static createNoteStatus(builder: flatbuffers.Builder, exists: boolean): flatbuffers.Offset;
    serialize(): Uint8Array;
    static deserialize(buffer: Uint8Array): NoteStatus;
    unpack(): NoteStatusT;
    unpackTo(_o: NoteStatusT): void;
}
export declare class NoteStatusT implements flatbuffers.IGeneratedObject {
    exists: boolean;
    constructor(exists?: boolean);
    pack(builder: flatbuffers.Builder): flatbuffers.Offset;
}
