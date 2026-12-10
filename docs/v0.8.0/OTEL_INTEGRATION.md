# CodeCursor v0.8.0 - OpenTelemetry Integration

## Scope

The traces signal only, in the OTLP/HTTP JSON encoding. Metrics and logs are out of scope for v0.8.0.

## Supported input

`ExportTraceServiceRequest` as JSON:

```
resourceSpans[]
  resource.attributes[]            { key, value: AnyValue }
  scopeSpans[]
    scope                          { name, version, attributes[] }
    spans[]
      traceId, spanId, parentSpanId          hex strings
      name, kind, startTimeUnixNano, endTimeUnixNano   (64-bit values as decimal strings)
      status                     { code, message }
      attributes[]               { key, value }
      events[]                   { timeUnixNano, name, attributes[] }
      links[]                    { traceId, spanId, attributes[] }
```

`AnyValue` is decoded into a typed value: `stringValue`, `boolValue`, `intValue` (decimal string), `doubleValue`,
`bytesValue` (base64), `arrayValue`, `kvlistValue`. 64-bit integers are parsed as `i64`/`u64`, never through `f64`.

| OTLP kind | Stored kind |
| --- | --- |
| 0 | unspecified |
| 1 | internal |
| 2 | server |
| 3 | client |
| 4 | producer |
| 5 | consumer |

Status code 0 = unset, 1 = ok, 2 = error (the description is preserved).

## Normalization

1. Decode JSON into typed request structs (`codecursor-runtime::otlp`).
2. Flatten `resourceSpans -> scopeSpans -> spans` into candidate spans carrying their resource attributes and scope.
3. Extract service identity from `service.name` (resource attributes, with a fallback to `unknown_service`).
4. Validate each span (see below) and assign it to its trace.
5. Derive trace start/end/root from the span set (root = span without a parent, or the earliest span).
6. Compute the dataset observation window from span timestamps.
7. Persist the dataset, traces and spans in one transaction.

## Validation

| Check | Rule |
| --- | --- |
| Trace ID | exactly 32 hex characters, not all zero |
| Span ID | exactly 16 hex characters, not all zero |
| Parent ID | absent, or 16 hex characters (may reference a span outside the dataset) |
| Timestamps | parse as `u64` decimal strings; `start <= end` |
| Duration | `end - start`, must not overflow |
| Status | known code, description bounded |
| Attributes | count, size and depth limits; JSON structure valid |
| Events / links | count limits |
| Span count | dataset limit |
| Payload size | request/file limit |

A span that fails is rejected with a diagnostic. If at least one span is valid, the dataset is stored with status
`partial` and the rejected count; if none is valid, the import fails and nothing is stored. A partial dataset is never
presented as complete.

## Fingerprint and duplicates

The fingerprint is SHA-256 over a canonical line per span (`trace_id|span_id|start|end|name|service`), sorted. This
is independent of JSON formatting and span ordering. A duplicate `(repository_id, fingerprint)` is reported before
insertion; the caller chooses skip, import under an explicit new name, or cancel. Repeated imports never multiply
the observed sample silently.

## Source revision

At import the service records the repository's current Git HEAD (`resolve_revision(root, "HEAD")`) as
`indexed_revision`. A dataset may also carry `source_revision` from exporter metadata
(`deployment.revision`, `service.version` or a configured attribute); when absent it is recorded as unknown.

## Protobuf - documented limitation

OTLP/HTTP Protobuf is **not implemented in v0.8.0**. The offline cargo cache has no `prost`, `prost-types`,
`opentelemetry-proto` or `tonic`, and the masterplan forbids shipping a partial binary decoder. The JSON path is
complete. When the official Protobuf definitions (or `opentelemetry-proto`) are available, the decoder is added
behind the same normalizer with wire-format fixtures; no other layer changes.

## Local receiver (optional)

- `POST /v1/traces`, `Content-Type: application/json` (the Protobuf content type is answered `415`).
- `Authorization: Bearer <token>` - the token is generated per session, never a fixed value.
- Binds `127.0.0.1` on an ephemeral (or explicitly configured) port, only after an explicit user action.
- Request size, span count and rate limits; `400` invalid, `401` unauthorized, `413` too large, `429` rate limited,
  `202` accepted.
- Rejected and accepted counts are exposed in the UI; the socket is released on stop or application exit, and
  accepted writes are flushed first.
- Exporter configuration shown to the user uses the live endpoint and token, e.g.
  `OTEL_EXPORTER_OTLP_ENDPOINT=http://127.0.0.1:<port>` and `OTEL_EXPORTER_OTLP_HEADERS=Authorization=Bearer <token>`.

## Dependencies

`serde_json` (present), `base64` (cached), `sha2` (present in the app), `flate2` (cached, only if gzip request bodies
are supported). No new network or async runtime is required for the receiver.
