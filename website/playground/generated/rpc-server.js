import * as fb0 from "./notes.js";
import { verifyRequest } from "flat-rpc/verify";
const requests = [
    { size: 0, align: 4, fields: [
            { slot: 4, required: false, vector: false, kind: "string" },
        ] },
];
import { Builder, ByteBuffer } from "flatbuffers";
function build_fb0_Note(builder, value) {
    if (typeof value !== "object" || value === null || Array.isArray(value))
        throw new TypeError("expected response object");
    const field_key = value.key;
    if (field_key !== undefined) {
        if (field_key !== null && typeof field_key !== "string")
            throw new TypeError("key must be string");
    }
    const offset_key = field_key == null ? 0 : builder.createString(field_key);
    const field_text = value.text;
    if (field_text !== undefined) {
        if (field_text !== null && typeof field_text !== "string")
            throw new TypeError("text must be string");
    }
    const offset_text = field_text == null ? 0 : builder.createString(field_text);
    fb0.Note.startNote(builder);
    if (field_key != null)
        fb0.Note.addKey(builder, offset_key);
    if (field_text != null)
        fb0.Note.addText(builder, offset_text);
    return fb0.Note.endNote(builder);
}
function build_fb0_NoteStatus(builder, value) {
    if (typeof value !== "object" || value === null || Array.isArray(value))
        throw new TypeError("expected response object");
    const field_exists = value.exists;
    if (field_exists !== undefined) {
        if (typeof field_exists !== "boolean")
            throw new TypeError("exists must be boolean");
    }
    fb0.NoteStatus.startNoteStatus(builder);
    if (field_exists != null)
        fb0.NoteStatus.addExists(builder, field_exists);
    return fb0.NoteStatus.endNoteStatus(builder);
}
function read_fb0_NoteKey(value) {
    return {
        key: value.key(),
    };
}
export const NotesService = {
    name: "notes.Notes",
    methods: {
        exists: {
            route: "notes.Notes.Exists",
            decode(bytes) {
                const checked = verifyRequest(bytes, requests, 0);
                return read_fb0_NoteKey(fb0.NoteKey.getRootAsNoteKey(new ByteBuffer(checked)));
            },
            encode(value) {
                const builder = new Builder();
                builder.finish(build_fb0_NoteStatus(builder, value));
                return builder.asUint8Array();
            },
        },
        get: {
            route: "notes.Notes.Get",
            decode(bytes) {
                const checked = verifyRequest(bytes, requests, 0);
                return read_fb0_NoteKey(fb0.NoteKey.getRootAsNoteKey(new ByteBuffer(checked)));
            },
            encode(value) {
                const builder = new Builder();
                builder.finish(build_fb0_Note(builder, value));
                return builder.asUint8Array();
            },
        },
    },
};
