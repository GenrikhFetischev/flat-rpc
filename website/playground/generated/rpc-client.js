import * as fb0 from "./notes.js";
import { verifyResponse } from "flat-rpc/verify";
const responses = [
    { size: 0, align: 4, fields: [
            { slot: 4, required: false, vector: false, kind: "string" },
            { slot: 6, required: false, vector: false, kind: "string" },
        ] },
    { size: 0, align: 4, fields: [
            { slot: 4, required: false, vector: false, kind: "bool" },
        ] },
];
import { Builder, ByteBuffer } from "flatbuffers";
function intercept(call, interceptors) {
    return interceptors.reduceRight((next, wrap) => wrap(next), call);
}
function safe(method) {
    return async (request, options) => {
        try {
            return { ok: true, value: await method(request, options) };
        }
        catch (error) {
            return { ok: false, error };
        }
    };
}
function build_fb0_NoteKey(builder, value) {
    const field_key = value.key;
    if (field_key !== undefined) {
        if (field_key !== null && typeof field_key !== "string")
            throw new TypeError("key must be string");
    }
    const offset_key = field_key == null ? 0 : builder.createString(field_key);
    fb0.NoteKey.startNoteKey(builder);
    if (field_key != null)
        fb0.NoteKey.addKey(builder, offset_key);
    return fb0.NoteKey.endNoteKey(builder);
}
function read_fb0_Note(value) {
    return {
        key: value.key(),
        text: value.text(),
    };
}
function read_fb0_NoteStatus(value) {
    return {
        exists: value.exists(),
    };
}
export function createNotesClient(call, interceptors = []) {
    const invoke = intercept(call, interceptors);
    return {
        async exists(request, options) {
            const builder = new Builder();
            builder.finish(build_fb0_NoteKey(builder, request));
            const bytes = await invoke("notes.Notes.Exists", builder.asUint8Array(), options);
            const checked = verifyResponse(bytes, responses, 1);
            const response = fb0.NoteStatus.getRootAsNoteStatus(new ByteBuffer(checked));
            return read_fb0_NoteStatus(response);
        },
        async get(request, options) {
            const builder = new Builder();
            builder.finish(build_fb0_NoteKey(builder, request));
            const bytes = await invoke("notes.Notes.Get", builder.asUint8Array(), options);
            const checked = verifyResponse(bytes, responses, 0);
            const response = fb0.Note.getRootAsNote(new ByteBuffer(checked));
            return read_fb0_Note(response);
        },
    };
}
export function createClient(call, interceptors = []) {
    const invoke = intercept(call, interceptors);
    const service0 = createNotesClient(invoke);
    return {
        notes: service0,
        safe: {
            notes: {
                exists: safe(service0.exists),
                get: safe(service0.get),
            },
        },
    };
}
