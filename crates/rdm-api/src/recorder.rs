//! The deterministic `.rdmrec` flight recorder: a binary container around a
//! PII-scrubbed, replayable recording of one studio session.
//!
//! Container layout (43-byte header + payload):
//!
//! | offset | size | field |
//! |--------|------|-------|
//! | 0..4   | 4    | magic bytes `b"RDMR"` |
//! | 4..6   | 2    | format version `1` (u16 LE, unknown versions rejected) |
//! | 6..7   | 1    | flags bitmask (`0x01` = DEFLATE, `0x02` = SCRUBBED) |
//! | 7..11  | 4    | `uncompressed_len` (u32 LE, zip-bomb guard) |
//! | 11..43 | 32   | SHA-256 of the uncompressed canonical JSON payload |
//! | 43..   | n    | payload (DEFLATE stream or raw UTF-8 JSON) |
//!
//! Every step fails closed: a truncated header, an unknown version, a
//! digest mismatch or an oversized declared plaintext aborts before any
//! large buffer is allocated, and the digest is verified **before** the
//! payload reaches `serde_json` (bit-flips, truncation and tampering can
//! never surface as a parse error).

use std::collections::BTreeMap;
use std::io::Read as _;
use std::io::Write as _;

use rdm_model::{Load, LoadKind, ProjectFile};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::handle::ProjectHandle;
use crate::handle::ReproStamp;
use crate::patch::{DirtyKind, Patch};
use crate::support::{ApiFault, ApiFaultKind, ApiResult};

/// Magic bytes of every `.rdmrec` container.
pub const RDMREC_MAGIC: [u8; 4] = *b"RDMR";
/// Container format version (unknown versions are rejected fail-closed).
pub const RDMREC_FORMAT_VERSION: u16 = 1;
/// Payload flag: the payload bytes are a raw DEFLATE stream.
pub const FLAG_DEFLATE: u8 = 0x01;
/// Payload flag: the recording passed through [`scrub_recording`].
pub const FLAG_SCRUBBED: u8 = 0x02;
/// Byte length of the fixed container header.
pub const RDMREC_HEADER_BYTES: usize = 43;
/// Zip-bomb guard: the declared plaintext can never exceed 16 MiB.
pub const MAX_RDMREC_PLAINTEXT_BYTES: usize = 16 * 1024 * 1024;
/// Canonical replacement of every redacted user-facing label.
pub const REDACTED: &str = "<redacted>";
/// Millimetres per metre (camera-pose quantization grid).
const MM_PER_M: f64 = 1000.0;
/// Sanitized log lines are capped at 512 bytes.
const MAX_LOG_MESSAGE_BYTES: usize = 512;

/// Quantizes a metre coordinate to integer millimetres (eliminates
/// floating-point jitter and shrinks camera-pose frames by ~60%).
#[must_use]
pub fn quantize_m_to_mm(m: f64) -> i32 {
    let scaled = (m * MM_PER_M).round();
    let clamped = scaled.clamp(f64::from(i32::MIN), f64::from(i32::MAX));
    clamped as i32
}

/// Truncates a string to `max_bytes` on a UTF-8 char boundary.
fn truncate_utf8(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let mut end = max_bytes;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

/// Replaces the whitespace-terminated token starting at `start` with
/// [`REDACTED`] (byte-safe on UTF-8 boundaries).
fn redact_token_at(sanitized: &mut String, start: usize) {
    let end = match sanitized[start..]
        .char_indices()
        .find(|(_, c)| c.is_whitespace())
    {
        Some((offset, _)) => start + offset,
        None => sanitized.len(),
    };
    sanitized.replace_range(start..end, REDACTED);
}

/// Sanitizes one console/unhandled log line: home-directory and absolute
/// path fragments become [`REDACTED`] and the message is capped at 512
/// bytes.
#[must_use]
pub fn sanitize_log_message(message: &str) -> String {
    let mut sanitized = truncate_utf8(message, MAX_LOG_MESSAGE_BYTES);
    for prefix in [
        "/home/",
        "/Users/",
        "/root/",
        "file://",
        "C:\\Users\\",
        "~/",
    ] {
        while let Some(start) = sanitized.find(prefix) {
            redact_token_at(&mut sanitized, start);
        }
    }
    sanitized
}

// ---------------------------------------------------------------------------
// Typed recording schema
// ---------------------------------------------------------------------------

/// Session manifest (frame 0 metadata).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordingManifest {
    /// Studio version that produced the recording.
    pub app_version: String,
    /// Reproduction stamp (solver version, normative pack hashes, model hash).
    pub repro_stamp: ReproStamp,
    /// Whether the recording passed through [`scrub_recording`].
    pub scrubbed: bool,
    /// Keyframe 0 — the project the session started from.
    pub initial_project: ProjectFile,
}

/// One recorded event with its monotonic delta since the previous frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordedFrame {
    /// Monotonic delta milliseconds since the previous frame.
    pub dt_ms: u32,
    /// The recorded event.
    pub event: RecordedEvent,
}

/// The seven recorded event families (serde-tagged `kind`, snake_case).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RecordedEvent {
    /// Full project snapshot (load, template, import, handle resync) —
    /// enables instant timeline scrubbing without replaying from t = 0.
    ModelKeyframe {
        /// Why the keyframe was emitted (`load_project`, `template`, ...).
        reason: String,
        /// The full project at this instant (boxed — a keyframe dwarfs the
        /// other variants and the enum moves through hot ring buffers).
        project: Box<ProjectFile>,
        /// Canonical model hash at this instant (asserted when non-empty).
        model_hash: String,
    },
    /// One applied reversible patch with its post-mutation canonical hash.
    ModelPatch {
        /// The patch as applied (allocated ids resolved).
        patch: Patch,
        /// Cache-invalidations triggered by the patch.
        dirty: DirtyKind,
        /// Canonical model hash after the mutation (replay assertion).
        post_hash: String,
    },
    /// Camera eye + orbit target quantized to integer millimetres.
    CameraPose {
        /// View preset label (`iso`, `top_xy`, ... or `free`).
        view: String,
        /// Camera eye position (mm, global axes).
        pos_mm: [i32; 3],
        /// OrbitControls target (mm, global axes).
        target_mm: [i32; 3],
    },
    /// One viewport pointerdown BVH raycast outcome (missed clicks and
    /// thin hitboxes become visible).
    PickProbe {
        /// Whether the raycast hit a beam.
        hit: bool,
        /// Hit beam id (`None` when the ray missed).
        beam_id: Option<u32>,
        /// Raycast duration in microseconds.
        latency_us: u32,
    },
    /// One solver execution across every lane (SOLVE_MODEL, LIVE_SOLVE,
    /// MODAL_ANALYSIS, ENGINE_CALL).
    SolveTelemetry {
        /// Solver lane (`solve_model`, `live_solve`, `modal_analysis`, ...).
        lane: String,
        /// Wall-clock duration in microseconds.
        duration_us: u64,
        /// Node count of the solved model.
        n_nodes: u32,
        /// Beam count of the solved model.
        n_beams: u32,
        /// Max von Mises utilization of the check (`None` when faulted).
        max_eta: Option<f64>,
        /// Fault kind when the solve failed.
        fault_kind: Option<String>,
    },
    /// One sanitized product-telemetry event (the 65-kind taxonomy).
    /// The event name rides `product_kind` on the wire because the
    /// internal serde tag already owns the `kind` key.
    ProductEvent {
        /// Event kind (e.g. `solve_attempted`).
        #[serde(rename = "product_kind")]
        kind: String,
        /// Sanitized allowlisted props.
        props: BTreeMap<String, serde_json::Value>,
    },
    /// One sanitized console error/warning or unhandled rejection.
    SanitizedLog {
        /// `error` | `warn` | `unhandled`.
        level: String,
        /// Path-sanitized, 512-byte-capped message.
        message: String,
    },
}

/// One recorded studio session (manifest + frames).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordingSession {
    /// Session manifest (frame 0 metadata).
    pub manifest: RecordingManifest,
    /// Ordered event frames.
    pub frames: Vec<RecordedFrame>,
}

/// Result of [`verify_recording_determinism`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReplayAuditReport {
    /// Total frames walked.
    pub total_frames: usize,
    /// Patches successfully replayed.
    pub patches_replayed: u64,
    /// Keyframes loaded (each reloads the handle from its project).
    pub keyframes_loaded: u64,
    /// Whether every recorded hash matched the replayed handle.
    pub deterministic: bool,
    /// Index of the first frame where the replay diverged.
    pub first_divergence_frame: Option<usize>,
}

impl RecordingSession {
    /// Builds a session manifest from an initial project (the repro stamp
    /// is computed through a real [`ProjectHandle`]).
    ///
    /// # Errors
    ///
    /// Returns an [`ApiFault`] when the project cannot be hashed.
    pub fn new(app_version: &str, initial_project: ProjectFile) -> ApiResult<Self> {
        let handle = ProjectHandle::from_project(initial_project.clone())?;
        Ok(Self {
            manifest: RecordingManifest {
                app_version: app_version.to_owned(),
                repro_stamp: handle.repro_stamp(),
                scrubbed: false,
                initial_project,
            },
            frames: Vec::new(),
        })
    }
}

// ---------------------------------------------------------------------------
// Binary container (encode / decode)
// ---------------------------------------------------------------------------

/// DEFLATE-compresses the canonical JSON payload (rust_backend, fast level —
/// the same dependency the vault and the note PDFs already use).
fn deflate_payload(plaintext: &[u8]) -> ApiResult<Vec<u8>> {
    let mut encoder = flate2::write::DeflateEncoder::new(
        Vec::with_capacity(plaintext.len() / 2),
        flate2::Compression::fast(),
    );
    encoder
        .write_all(plaintext)
        .map_err(|e| ApiFault::new(ApiFaultKind::Internal, format!("deflate write failed: {e}")))?;
    encoder.finish().map_err(|e| {
        ApiFault::new(
            ApiFaultKind::Internal,
            format!("deflate finish failed: {e}"),
        )
    })
}

/// Inflates a DEFLATE stream, reading at most `expected_len + 1` bytes so a
/// lying container can never allocate beyond the zip-bomb guard.
fn inflate_payload(body: &[u8], expected_len: usize) -> ApiResult<Vec<u8>> {
    let cap = u64::try_from(expected_len.saturating_add(1))
        .map_err(|_| ApiFault::new(ApiFaultKind::InvalidPayload, "plaintext length overflow"))?;
    let mut decoder = flate2::read::DeflateDecoder::new(body).take(cap);
    let mut plaintext = Vec::with_capacity(expected_len);
    decoder
        .read_to_end(&mut plaintext)
        .map_err(|e| ApiFault::new(ApiFaultKind::InvalidPayload, format!("inflate failed: {e}")))?;
    if plaintext.len() != expected_len {
        return Err(ApiFault::new(
            ApiFaultKind::InvalidPayload,
            format!(
                "inflated length {} does not match declared {}",
                plaintext.len(),
                expected_len
            ),
        ));
    }
    Ok(plaintext)
}

/// Encodes one recording session into the 43-byte-header `.rdmrec`
/// container (optionally DEFLATE-compressed; the SCRUBBED flag mirrors
/// `session.manifest.scrubbed`).
///
/// # Errors
///
/// Returns an [`ApiFault`] when serialization, compression or the
/// plaintext-size guard fails.
pub fn encode_recording(session: &RecordingSession, compress: bool) -> ApiResult<Vec<u8>> {
    let payload = serde_json::to_vec(session)
        .map_err(|e| ApiFault::new(ApiFaultKind::Internal, format!("serialize failed: {e}")))?;
    if payload.len() > MAX_RDMREC_PLAINTEXT_BYTES {
        return Err(ApiFault::new(
            ApiFaultKind::InvalidPayload,
            format!(
                "recording plaintext {} exceeds the {}-byte guard",
                payload.len(),
                MAX_RDMREC_PLAINTEXT_BYTES
            ),
        ));
    }
    let mut flags = 0u8;
    let body = if compress {
        flags |= FLAG_DEFLATE;
        deflate_payload(&payload)?
    } else {
        payload.clone()
    };
    if session.manifest.scrubbed {
        flags |= FLAG_SCRUBBED;
    }
    let uncompressed_len = u32::try_from(payload.len())
        .map_err(|_| ApiFault::new(ApiFaultKind::InvalidPayload, "plaintext length overflow"))?;
    let mut out = Vec::with_capacity(RDMREC_HEADER_BYTES + body.len());
    out.extend_from_slice(&RDMREC_MAGIC);
    out.extend_from_slice(&RDMREC_FORMAT_VERSION.to_le_bytes());
    out.push(flags);
    out.extend_from_slice(&uncompressed_len.to_le_bytes());
    out.extend_from_slice(&Sha256::digest(&payload));
    out.extend_from_slice(&body);
    Ok(out)
}

/// Decodes a `.rdmrec` container (fail-closed: magic, version, header
/// length, zip-bomb guard, SHA-256 digest and exact payload length are all
/// verified before the payload reaches the JSON parser).
///
/// # Errors
///
/// Returns an [`ApiFault`] on every malformed or tampered container.
pub fn decode_recording(bytes: &[u8]) -> ApiResult<RecordingSession> {
    if bytes.len() < RDMREC_HEADER_BYTES {
        return Err(ApiFault::new(
            ApiFaultKind::InvalidPayload,
            format!(
                "truncated header: {} bytes (need {})",
                bytes.len(),
                RDMREC_HEADER_BYTES
            ),
        ));
    }
    if bytes[0..4] != RDMREC_MAGIC {
        return Err(ApiFault::new(ApiFaultKind::InvalidPayload, "invalid magic"));
    }
    let version = u16::from_le_bytes(
        bytes[4..6]
            .try_into()
            .map_err(|_| ApiFault::new(ApiFaultKind::InvalidPayload, "header slice error"))?,
    );
    if version != RDMREC_FORMAT_VERSION {
        return Err(ApiFault::new(
            ApiFaultKind::InvalidPayload,
            format!("unsupported container version {version}"),
        ));
    }
    let flags = bytes[6];
    let deflate = flags & FLAG_DEFLATE != 0;
    let declared_len = u32::from_le_bytes(
        bytes[7..11]
            .try_into()
            .map_err(|_| ApiFault::new(ApiFaultKind::InvalidPayload, "header slice error"))?,
    );
    let declared_len = usize::try_from(declared_len)
        .map_err(|_| ApiFault::new(ApiFaultKind::InvalidPayload, "plaintext length overflow"))?;
    // Zip-bomb guard BEFORE any decompression buffer is allocated.
    if declared_len > MAX_RDMREC_PLAINTEXT_BYTES {
        return Err(ApiFault::new(
            ApiFaultKind::InvalidPayload,
            format!(
                "declared plaintext {declared_len} exceeds the {MAX_RDMREC_PLAINTEXT_BYTES}-byte guard"
            ),
        ));
    }
    let digest: [u8; 32] = bytes[11..43]
        .try_into()
        .map_err(|_| ApiFault::new(ApiFaultKind::InvalidPayload, "header slice error"))?;
    let body = &bytes[43..];
    let plaintext = if deflate {
        inflate_payload(body, declared_len)?
    } else if body.len() != declared_len {
        return Err(ApiFault::new(
            ApiFaultKind::InvalidPayload,
            format!(
                "payload length {} does not match declared {declared_len}",
                body.len()
            ),
        ));
    } else {
        body.to_vec()
    };
    let actual_digest = Sha256::digest(&plaintext);
    if actual_digest.as_slice() != digest {
        return Err(ApiFault::new(
            ApiFaultKind::InvalidPayload,
            "sha256 payload digest mismatch",
        ));
    }
    serde_json::from_slice(&plaintext)
        .map_err(|e| ApiFault::new(ApiFaultKind::InvalidPayload, format!("payload JSON: {e}")))
}

// ---------------------------------------------------------------------------
// PII scrubber
// ---------------------------------------------------------------------------

/// Redacts a user-authored label in place (empty labels stay empty).
fn redact_label(label: &mut String) {
    if !label.is_empty() {
        REDACTED.clone_into(label);
    }
}

/// Redacts user-authored labels (project name, member groups, storey
/// levels) of one project in place.
fn redact_project_labels(project: &mut ProjectFile) {
    redact_label(&mut project.name);
    for group in &mut project.structure.groups {
        redact_label(&mut group.name);
    }
    for level in &mut project.structure.levels {
        if let Some(name) = level.name.as_mut() {
            redact_label(name);
        }
    }
}

/// Zeroed global force/moment vector (the scrubbed load action).
const REDACTED_FORCES: rdm_model::GlobalForces = rdm_model::GlobalForces {
    fx: 0.0,
    fy: 0.0,
    fz: 0.0,
    mx: 0.0,
    my: 0.0,
    mz: 0.0,
};

/// Zeroed distributed-load direction (the scrubbed load action).
const REDACTED_DIRECTION: rdm_model::Direction = rdm_model::Direction {
    x: 0.0,
    y: 0.0,
    z: 0.0,
};

/// Zeroes the load magnitudes of one load (case + topology references
/// survive; the physical action is stripped).
#[must_use]
fn redact_load_values(load: &Load) -> Load {
    let kind = match load.kind {
        LoadKind::Nodal { node_id, forces: _ } => LoadKind::Nodal {
            node_id,
            forces: REDACTED_FORCES,
        },
        LoadKind::PointOnSpan {
            beam_id,
            position_ratio: _,
            forces: _,
        } => LoadKind::PointOnSpan {
            beam_id,
            position_ratio: 0.0,
            forces: REDACTED_FORCES,
        },
        LoadKind::Trapezoid {
            beam_id,
            q_start: _,
            q_end: _,
            direction: _,
            a_start,
            a_end,
            local_axes,
        } => LoadKind::Trapezoid {
            beam_id,
            q_start: 0.0,
            q_end: 0.0,
            direction: REDACTED_DIRECTION,
            a_start,
            a_end,
            local_axes,
        },
        LoadKind::Thermal {
            beam_id,
            delta_t: _,
            delta_ty: _,
            delta_tz: _,
        } => LoadKind::Thermal {
            beam_id,
            delta_t: 0.0,
            delta_ty: 0.0,
            delta_tz: 0.0,
        },
        LoadKind::AccelerationField {
            ax_g: _,
            ay_g: _,
            az_g: _,
        } => LoadKind::AccelerationField {
            ax_g: 0.0,
            ay_g: 0.0,
            az_g: 0.0,
        },
    };
    Load {
        case: load.case,
        kind,
    }
}

/// Zeroes spring stiffnesses and settlements of one support (topology
/// survives).
fn redact_support_values(support: &mut rdm_model::Support) {
    support.spring_stiffness = [0.0; 6];
    support.settlement = [0.0; 6];
}

/// Strips the geometry of one project in place: node coordinates, load
/// magnitudes, surface polygons, spring stiffnesses and settlements are
/// zeroed while every id / connectivity / count survives (so the topology
/// counts `n_nodes` / `n_beams` / `n_supports` / `n_loads` stay exact and
/// the section + material tables keep the patch references resolvable).
fn redact_project_geometry(project: &mut ProjectFile) {
    for node in &mut project.structure.nodes {
        node.x = 0.0;
        node.y = 0.0;
        node.z = 0.0;
    }
    project.structure.loads = project
        .structure
        .loads
        .iter()
        .map(redact_load_values)
        .collect();
    for support in &mut project.structure.supports {
        redact_support_values(support);
    }
    for surface in &mut project.structure.surfaces {
        surface.polygon = vec![Default::default(); surface.polygon.len()];
        for hole in &mut surface.holes {
            *hole = vec![Default::default(); hole.len()];
        }
    }
}

/// Strips the geometry of one patch (variant tags and ids survive;
/// coordinates, load magnitudes, spring stiffnesses and settlements are
/// zeroed).
#[must_use]
fn redact_patch_geometry(patch: &Patch) -> Patch {
    match patch {
        Patch::AddNode { node } => Patch::AddNode {
            node: rdm_model::Node::new(node.id, 0.0, 0.0, 0.0),
        },
        Patch::MoveNode {
            node_id,
            position: _,
        } => Patch::MoveNode {
            node_id: *node_id,
            position: [0.0; 3],
        },
        Patch::AddLoad { load_id, load } => Patch::AddLoad {
            load_id: *load_id,
            load: redact_load_values(load),
        },
        Patch::ReplaceLoad { load_id, load } => Patch::ReplaceLoad {
            load_id: *load_id,
            load: redact_load_values(load),
        },
        Patch::AddSupport { support } => {
            let mut redacted = *support;
            redact_support_values(&mut redacted);
            Patch::AddSupport { support: redacted }
        }
        Patch::AddSurface { surface } => {
            let mut redacted = surface.clone();
            redacted.polygon = vec![Default::default(); redacted.polygon.len()];
            for hole in &mut redacted.holes {
                *hole = vec![Default::default(); hole.len()];
            }
            Patch::AddSurface { surface: redacted }
        }
        // Topology / designation / settings patches carry no coordinates.
        Patch::DeleteNode { .. }
        | Patch::AddMember { .. }
        | Patch::SetMemberSection { .. }
        | Patch::SetMemberMaterial { .. }
        | Patch::SetMemberReleases { .. }
        | Patch::DeleteMember { .. }
        | Patch::DeleteLoad { .. }
        | Patch::DeleteSupport { .. }
        | Patch::DeleteSurface { .. }
        | Patch::AddHinge { .. }
        | Patch::DeleteHinge { .. }
        | Patch::SetSettings { .. } => patch.clone(),
    }
}

/// Produces a PII-scrubbed copy of the recording.
///
/// Without `strip_geometry`: project/group/level names are replaced by
/// [`REDACTED`] and every [`RecordedEvent::SanitizedLog`] line is
/// path-sanitized. With `strip_geometry = true` (automatic background beta
/// telemetry): node coordinates, load magnitudes, surface polygons, spring
/// stiffnesses and settlements are additionally zeroed across the initial
/// project, every [`RecordedEvent::ModelKeyframe`] snapshot and every
/// [`RecordedEvent::ModelPatch`] payload — while variant tags, ids and
/// topology counts survive. The returned session is flagged scrubbed
/// (hash assertions are dropped — a stripped model is no longer
/// hash-replayable) and the container encoder mirrors it in
/// `FLAG_SCRUBBED`.
///
/// # Errors
///
/// Returns an [`ApiFault`] when the scrubbed initial project cannot be
/// opened (a malformed recorded project).
pub fn scrub_recording(
    session: &RecordingSession,
    strip_geometry: bool,
) -> ApiResult<RecordingSession> {
    let mut initial = session.manifest.initial_project.clone();
    redact_project_labels(&mut initial);
    if strip_geometry {
        redact_project_geometry(&mut initial);
    }
    let handle = ProjectHandle::from_project(initial.clone())?;
    let mut scrubbed = RecordingSession {
        manifest: RecordingManifest {
            app_version: session.manifest.app_version.clone(),
            repro_stamp: handle.repro_stamp(),
            scrubbed: true,
            initial_project: initial,
        },
        frames: Vec::with_capacity(session.frames.len()),
    };
    for frame in &session.frames {
        let event = match &frame.event {
            RecordedEvent::ModelKeyframe {
                reason,
                project,
                model_hash: _,
            } => {
                let mut project = project.as_ref().clone();
                redact_project_labels(&mut project);
                if strip_geometry {
                    redact_project_geometry(&mut project);
                }
                RecordedEvent::ModelKeyframe {
                    reason: reason.clone(),
                    model_hash: String::new(),
                    project: Box::new(project),
                }
            }
            RecordedEvent::ModelPatch {
                patch,
                dirty,
                post_hash: _,
            } => RecordedEvent::ModelPatch {
                patch: if strip_geometry {
                    redact_patch_geometry(patch)
                } else {
                    patch.clone()
                },
                dirty: *dirty,
                post_hash: String::new(),
            },
            RecordedEvent::SanitizedLog { level, message } => RecordedEvent::SanitizedLog {
                level: level.clone(),
                message: sanitize_log_message(message),
            },
            other => other.clone(),
        };
        scrubbed.frames.push(RecordedFrame {
            dt_ms: frame.dt_ms,
            event,
        });
    }
    Ok(scrubbed)
}

// ---------------------------------------------------------------------------
// Deterministic replay verifier
// ---------------------------------------------------------------------------

/// Replays every recorded [`RecordedEvent::ModelKeyframe`] /
/// [`RecordedEvent::ModelPatch`] through a real [`ProjectHandle`],
/// asserting the recorded post-mutation canonical hash at every frame.
///
/// The handle restarts from `manifest.initial_project`, reloads from every
/// keyframe project and applies every patch in order; the first hash
/// mismatch, invalid keyframe or rejected patch stops the audit and is
/// reported as `first_divergence_frame`. Empty hash assertions (scrubbed
/// recordings) are skipped, never failed.
///
/// # Errors
///
/// Returns an [`ApiFault`] only when the initial project itself cannot be
/// opened (per-frame divergence is reported in the report, not as a fault).
pub fn verify_recording_determinism(session: &RecordingSession) -> ApiResult<ReplayAuditReport> {
    let mut handle = ProjectHandle::from_project(session.manifest.initial_project.clone())?;
    let mut patches_replayed = 0u64;
    let mut keyframes_loaded = 0u64;
    let mut deterministic = true;
    let mut first_divergence_frame = None;
    for (index, frame) in session.frames.iter().enumerate() {
        match &frame.event {
            RecordedEvent::ModelKeyframe {
                reason: _,
                project,
                model_hash,
            } => {
                keyframes_loaded += 1;
                match ProjectHandle::from_project(project.as_ref().clone()) {
                    Ok(reopened) => {
                        if !model_hash.is_empty() && reopened.model_hash() != model_hash {
                            deterministic = false;
                        }
                        handle = reopened;
                    }
                    Err(_) => {
                        deterministic = false;
                    }
                }
            }
            RecordedEvent::ModelPatch {
                patch,
                dirty: _,
                post_hash,
            } => match handle.apply_patch(patch.clone()) {
                Ok(_) => {
                    patches_replayed += 1;
                    if !post_hash.is_empty() && handle.model_hash() != post_hash {
                        deterministic = false;
                    }
                }
                Err(_) => {
                    deterministic = false;
                }
            },
            _ => {}
        }
        if !deterministic {
            first_divergence_frame = Some(index);
            break;
        }
    }
    Ok(ReplayAuditReport {
        total_frames: session.frames.len(),
        patches_replayed,
        keyframes_loaded,
        deterministic,
        first_divergence_frame,
    })
}

// ---------------------------------------------------------------------------
// Store-patch envelope normalization
// ---------------------------------------------------------------------------

/// PascalCase store patch variants mapped onto the serde-tagged snake_case
/// kinds of [`Patch`] (the store's canonical externally-tagged shape —
/// `{ "MoveNode": { ... } }` — is accepted everywhere a patch payload is).
const STORE_PATCH_VARIANTS: [(&str, &str); 18] = [
    ("AddNode", "add_node"),
    ("MoveNode", "move_node"),
    ("DeleteNode", "delete_node"),
    ("AddMember", "add_member"),
    ("SetMemberSection", "set_member_section"),
    ("SetMemberMaterial", "set_member_material"),
    ("SetMemberReleases", "set_member_releases"),
    ("DeleteMember", "delete_member"),
    ("AddLoad", "add_load"),
    ("ReplaceLoad", "replace_load"),
    ("DeleteLoad", "delete_load"),
    ("AddSupport", "add_support"),
    ("DeleteSupport", "delete_support"),
    ("AddSurface", "add_surface"),
    ("DeleteSurface", "delete_surface"),
    ("AddHinge", "add_hinge"),
    ("DeleteHinge", "delete_hinge"),
    ("SetSettings", "set_settings"),
];

/// Parses one patch payload accepting BOTH the serde-tagged internal shape
/// (`{ "kind": "move_node", ... }`) and the store's externally-tagged
/// envelope (`{ "MoveNode": { ... } }`).
///
/// # Errors
///
/// Returns an [`ApiFault`] when the payload matches neither shape or the
/// inner fields are invalid.
pub fn coerce_store_patch_json(patch_json: &str) -> ApiResult<Patch> {
    let value: serde_json::Value = serde_json::from_str(patch_json)
        .map_err(|e| ApiFault::new(ApiFaultKind::InvalidPayload, format!("patch JSON: {e}")))?;
    let normalized = match value {
        serde_json::Value::Object(ref map) if map.contains_key("kind") => value,
        serde_json::Value::Object(map) => {
            let variant = match map.keys().next() {
                Some(first) => first.clone(),
                None => {
                    return Err(ApiFault::new(
                        ApiFaultKind::InvalidPayload,
                        "empty patch object",
                    ));
                }
            };
            let kind = match STORE_PATCH_VARIANTS
                .iter()
                .find(|(name, _)| *name == variant)
            {
                Some((_, kind)) => (*kind).to_owned(),
                None => {
                    return Err(ApiFault::new(
                        ApiFaultKind::InvalidPayload,
                        format!("unknown store patch variant {variant}"),
                    ));
                }
            };
            let inner = match map.values().next() {
                Some(first) => first.clone(),
                None => {
                    return Err(ApiFault::new(
                        ApiFaultKind::InvalidPayload,
                        "empty patch payload",
                    ));
                }
            };
            let mut normalized = serde_json::Map::new();
            normalized.insert("kind".to_owned(), serde_json::Value::String(kind));
            match inner {
                serde_json::Value::Object(fields) => {
                    for (key, field) in fields {
                        normalized.insert(key, field);
                    }
                }
                serde_json::Value::Null => {}
                other => {
                    return Err(ApiFault::new(
                        ApiFaultKind::InvalidPayload,
                        format!("unexpected patch payload {other}"),
                    ));
                }
            }
            serde_json::Value::Object(normalized)
        }
        other => {
            return Err(ApiFault::new(
                ApiFaultKind::InvalidPayload,
                format!("unexpected patch payload {other}"),
            ));
        }
    };
    serde_json::from_value(normalized)
        .map_err(|e| ApiFault::new(ApiFaultKind::InvalidPayload, format!("patch fields: {e}")))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use proptest::prelude::*;
    use rdm_model::geometry::{Beam, Node, SectionProperties, SectionShape};
    use rdm_model::project::{Level, MemberGroup};
    use rdm_model::{GlobalForces, Load, LoadCase, LoadKind, MaterialProperties};

    use super::*;

    fn sample_project(name: &str) -> ProjectFile {
        let mut s = rdm_model::Structure::default();
        s.sections.insert(
            "IPE 200".to_owned(),
            SectionProperties {
                shape: SectionShape::DoubleSymmetricI,
                a: 2.85e-3,
                iy: 1.943e-5,
                iz: 1.424e-6,
                it: 6.846e-8,
                iw: Some(1.2746e-8),
                wel_y: 1.943e-4,
                wel_z: 2.847e-5,
                wpl_y: Some(2.206e-4),
                wpl_z: Some(4.461e-5),
                h: Some(0.2),
                b: Some(0.1),
                tw: Some(0.0056),
                tf: Some(0.0085),
                r: Some(0.012),
            },
        );
        s.sections.insert(
            "IPE 300".to_owned(),
            SectionProperties {
                shape: SectionShape::DoubleSymmetricI,
                a: 5.381e-3,
                iy: 8.356e-5,
                iz: 6.046e-6,
                it: 1.968e-7,
                iw: Some(5.221e-8),
                wel_y: 5.571e-4,
                wel_z: 7.276e-5,
                wpl_y: Some(6.286e-4),
                wpl_z: Some(8.816e-5),
                h: Some(0.3),
                b: Some(0.15),
                tw: Some(0.0071),
                tf: Some(0.0107),
                r: Some(0.015),
            },
        );
        s.materials.insert(
            "S235JR".to_owned(),
            MaterialProperties {
                e: 210e9,
                g: 81e9,
                nu: 0.3,
                rho: 7850.0,
                fy: 235e6,
                fu: 360e6,
                alpha_t: 1.2e-5,
            },
        );
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 4.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.supports.push(rdm_model::Support {
            node_id: 1,
            locked_dofs: [true; 6],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        ProjectFile::new(name, s)
    }

    fn tip_load(fz: f64) -> Load {
        Load {
            case: LoadCase::Permanent,
            kind: LoadKind::Nodal {
                node_id: 2,
                forces: GlobalForces::vertical(fz),
            },
        }
    }

    /// Applies every patch to a real handle, recording frames with the
    /// post-mutation canonical hash (the exact live-recording path).
    fn recorded_session(patch_list: &[Patch]) -> RecordingSession {
        let project = sample_project("Recorder demo");
        let mut session = RecordingSession::new("test-app", project).expect("session");
        let mut handle =
            ProjectHandle::from_project(session.manifest.initial_project.clone()).expect("handle");
        for patch in patch_list {
            let outcome = handle.apply_patch(patch.clone()).expect("patch applied");
            session.frames.push(RecordedFrame {
                dt_ms: 5,
                event: RecordedEvent::ModelPatch {
                    patch: outcome.applied,
                    dirty: outcome.dirty,
                    post_hash: handle.model_hash().to_owned(),
                },
            });
        }
        session
    }

    fn deterministic_sequence() -> Vec<Patch> {
        vec![
            Patch::AddNode {
                node: Node::new(3, 4.0, 3.0, 0.0),
            },
            Patch::AddMember {
                beam: Beam::frame(2, 2, 3, "IPE 200", "S235JR"),
            },
            Patch::MoveNode {
                node_id: 3,
                position: [5.0, 3.5, 0.0],
            },
            Patch::SetMemberSection {
                beam_id: 1,
                section_id: "IPE 300".to_owned(),
            },
            Patch::AddLoad {
                load_id: 0,
                load: tip_load(-1_000.0),
            },
        ]
    }

    #[test]
    fn binary_round_trip_preserves_the_session() {
        let session = recorded_session(&deterministic_sequence());
        for compress in [false, true] {
            let bytes = encode_recording(&session, compress).expect("encode");
            assert_eq!(&bytes[0..4], b"RDMR");
            let decoded = decode_recording(&bytes).expect("decode");
            assert_eq!(decoded, session, "round trip (compress={compress})");
        }
    }

    #[test]
    fn container_header_carries_flags_and_digest() {
        let session = recorded_session(&[]);
        let raw = encode_recording(&session, false).expect("encode");
        assert_eq!(raw[6] & FLAG_DEFLATE, 0);
        let compressed = encode_recording(&session, true).expect("encode");
        assert_eq!(compressed[6] & FLAG_DEFLATE, FLAG_DEFLATE);
        assert!(compressed.len() < raw.len(), "deflate shrinks JSON");
        let scrubbed = scrub_recording(&session, false).expect("scrub");
        let scrubbed_bytes = encode_recording(&scrubbed, false).expect("encode scrubbed");
        assert_eq!(scrubbed_bytes[6] & FLAG_SCRUBBED, FLAG_SCRUBBED);
    }

    #[test]
    fn fail_closed_rejects_malformed_containers() {
        let session = recorded_session(&deterministic_sequence());
        let mut bytes = encode_recording(&session, false).expect("encode");

        // Truncated header.
        let truncated = bytes[..20].to_vec();
        assert!(decode_recording(&truncated).is_err(), "truncated header");

        // Invalid magic.
        let mut bad_magic = bytes.clone();
        bad_magic[0] = b'X';
        assert!(decode_recording(&bad_magic).is_err(), "invalid magic");

        // Unsupported version.
        let mut bad_version = bytes.clone();
        bad_version[4] = 0x09;
        bad_version[5] = 0x00;
        assert!(decode_recording(&bad_version).is_err(), "bad version");

        // SHA-256 payload mismatch (bit-flip in the payload).
        let last = bytes.len() - 1;
        bytes[last] ^= 0x01;
        assert!(decode_recording(&bytes).is_err(), "digest mismatch");

        // Zip bomb: declared plaintext beyond the 16 MiB guard.
        let mut bomb = encode_recording(&session, false).expect("encode");
        let declared = u32::try_from(MAX_RDMREC_PLAINTEXT_BYTES + 1).expect("u32");
        bomb[7..11].copy_from_slice(&declared.to_le_bytes());
        let error = decode_recording(&bomb).expect_err("zip bomb rejected");
        assert!(
            error.message.contains("guard"),
            "zip-bomb guard message: {}",
            error.message
        );
    }

    #[test]
    fn scrubber_redacts_labels_and_log_paths() {
        let mut project = sample_project("Résidence Martin");
        project.structure.groups.push(MemberGroup {
            id: 1,
            name: "Ferme Est".to_owned(),
            beam_ids: vec![1],
        });
        project.structure.levels.push(Level {
            id: 1,
            elevation: 3.0,
            name: Some("R+1".to_owned()),
        });
        let mut session = RecordingSession::new("test-app", project).expect("session");
        session.frames.push(RecordedFrame {
            dt_ms: 1,
            event: RecordedEvent::SanitizedLog {
                level: "error".to_owned(),
                message: "failed to read /home/jean/modele.rdm: no such file".to_owned(),
            },
        });
        session.frames.push(RecordedFrame {
            dt_ms: 2,
            event: RecordedEvent::SanitizedLog {
                level: "warn".to_owned(),
                message: "config loaded from ~/rdm/config.json".to_owned(),
            },
        });

        let scrubbed = scrub_recording(&session, false).expect("scrub");
        assert!(scrubbed.manifest.scrubbed);
        assert_eq!(scrubbed.manifest.initial_project.name, REDACTED);
        assert_eq!(
            scrubbed.manifest.initial_project.structure.groups[0].name,
            REDACTED
        );
        assert_eq!(
            scrubbed.manifest.initial_project.structure.levels[0]
                .name
                .as_deref(),
            Some(REDACTED)
        );
        for frame in &scrubbed.frames {
            if let RecordedEvent::SanitizedLog { message, .. } = &frame.event {
                assert!(!message.contains("/home/"), "path leaked: {message}");
                assert!(!message.contains("~/"), "home path leaked: {message}");
            }
        }

        // Geometry untouched without strip_geometry.
        assert_eq!(
            scrubbed.manifest.initial_project.structure.nodes[1].x, 4.0,
            "coordinates survive a label-only scrub"
        );
    }

    #[test]
    fn scrubber_strips_geometry_but_keeps_topology_counts() {
        let session = recorded_session(&deterministic_sequence());
        let before = &session.manifest.initial_project.structure;
        let scrubbed = scrub_recording(&session, true).expect("scrub");
        let after = &scrubbed.manifest.initial_project.structure;
        assert_eq!(after.nodes.len(), before.nodes.len(), "n_nodes preserved");
        assert_eq!(after.beams.len(), before.beams.len(), "n_beams preserved");
        assert_eq!(after.loads.len(), before.loads.len(), "n_loads preserved");
        assert_eq!(
            after.supports.len(),
            before.supports.len(),
            "n_supports preserved"
        );
        for node in &after.nodes {
            assert_eq!(node.x, 0.0);
            assert_eq!(node.y, 0.0);
            assert_eq!(node.z, 0.0);
        }
        for load in &after.loads {
            if let LoadKind::Nodal { forces, .. } = &load.kind {
                assert_eq!(forces.fz, 0.0, "load magnitude stripped");
            }
        }
        // Patch variant tags survive with stripped coordinates.
        let mut saw_move_node = false;
        for frame in &scrubbed.frames {
            if let RecordedEvent::ModelPatch {
                patch: Patch::MoveNode { position, .. },
                ..
            } = &frame.event
            {
                saw_move_node = true;
                assert_eq!(*position, [0.0; 3], "patch coordinates stripped");
            }
        }
        assert!(saw_move_node, "MoveNode variant tag preserved");
    }

    #[test]
    fn replay_verifier_reports_deterministic_sequences() {
        let session = recorded_session(&deterministic_sequence());
        let report = verify_recording_determinism(&session).expect("verify");
        assert!(report.deterministic);
        assert_eq!(report.patches_replayed, 5);
        assert_eq!(report.keyframes_loaded, 0);
        assert_eq!(report.first_divergence_frame, None);
    }

    #[test]
    fn replay_verifier_flags_injected_hash_drift() {
        let mut session = recorded_session(&deterministic_sequence());
        if let RecordedEvent::ModelPatch { post_hash, .. } = &mut session.frames[2].event {
            *post_hash = format!("drifted-{}", post_hash.len());
        }
        let report = verify_recording_determinism(&session).expect("verify");
        assert!(!report.deterministic);
        assert_eq!(report.first_divergence_frame, Some(2));
    }

    #[test]
    fn replay_verifier_loads_keyframes_and_detects_rejected_patches() {
        let project = sample_project("Keyframe demo");
        let mut session = RecordingSession::new("test-app", project).expect("session");
        let mut handle =
            ProjectHandle::from_project(session.manifest.initial_project.clone()).expect("handle");
        let outcome = handle
            .apply_patch(Patch::AddNode {
                node: Node::new(3, 2.0, 1.0, 0.0),
            })
            .expect("add node");
        session.frames.push(RecordedFrame {
            dt_ms: 4,
            event: RecordedEvent::ModelPatch {
                patch: outcome.applied,
                dirty: outcome.dirty,
                post_hash: handle.model_hash().to_owned(),
            },
        });
        // Mid-session keyframe: a full snapshot with its hash.
        session.frames.push(RecordedFrame {
            dt_ms: 9,
            event: RecordedEvent::ModelKeyframe {
                reason: "template".to_owned(),
                project: Box::new(handle.project().clone()),
                model_hash: handle.model_hash().to_owned(),
            },
        });
        // A rejected patch (unknown node) must flag the divergence.
        session.frames.push(RecordedFrame {
            dt_ms: 3,
            event: RecordedEvent::ModelPatch {
                patch: Patch::MoveNode {
                    node_id: 99,
                    position: [0.0; 3],
                },
                dirty: DirtyKind::Geometry,
                post_hash: String::new(),
            },
        });
        let report = verify_recording_determinism(&session).expect("verify");
        assert!(!report.deterministic);
        assert_eq!(report.keyframes_loaded, 1);
        assert_eq!(report.patches_replayed, 1);
        assert_eq!(report.first_divergence_frame, Some(2));
    }

    #[test]
    fn scrubbed_recordings_still_replay_without_hash_assertions() {
        let session = recorded_session(&deterministic_sequence());
        let scrubbed = scrub_recording(&session, true).expect("scrub");
        let report = verify_recording_determinism(&scrubbed).expect("verify");
        // Stripped coordinates change geometry but the topology stays
        // valid, so every patch replays; empty post-hash assertions never
        // count as drift.
        assert!(report.deterministic);
        assert_eq!(report.first_divergence_frame, None);
    }

    #[test]
    fn store_patch_envelope_is_normalized() {
        let store_format = r#"{"MoveNode":{"node_id":5,"position":[1.0,2.0,3.0]}}"#;
        let internal_format = r#"{"kind":"move_node","node_id":5,"position":[1.0,2.0,3.0]}"#;
        let from_store = coerce_store_patch_json(store_format).expect("store format");
        let internal: Patch = serde_json::from_str(internal_format).expect("internal format");
        assert_eq!(from_store, internal);
        assert!(
            coerce_store_patch_json(r#"{"Nonsense":{}}"#).is_err(),
            "unknown variant rejected"
        );
    }

    #[test]
    fn quantization_and_log_sanitation_are_stable() {
        assert_eq!(quantize_m_to_mm(1.23456), 1235);
        assert_eq!(quantize_m_to_mm(-0.0004), 0);
        assert_eq!(sanitize_log_message("x"), "x");
        let long = "é".repeat(600);
        assert_eq!(sanitize_log_message(&long).len(), 512, "utf-8 safe cap");
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 100, ..ProptestConfig::default() })]

        /// 100 generated recordings (keyframes, patches, quantized camera
        /// poses, pick probes, solve telemetry, product events, logs) round
        /// -trip identically through `encode_recording` / `decode_recording`
        /// (compressed and raw lanes alternate by case index).
        #[test]
        fn binary_round_trip_property(
            seed in 0u64..100,
            move_dx in -9.0f64..9.0,
            force_z in -9_999.0f64..-1.0,
            cam_x in -99_999i32..99_999,
            cam_z in 1i32..99_999,
            latency in 1u32..9_999,
            duration_us in 1_000u64..9_999_999,
        ) {
            let mut session = RecordingSession::new("prop-app", sample_project("Proptest")).expect("session");
            let mut handle =
                ProjectHandle::from_project(session.manifest.initial_project.clone()).expect("handle");
            let outcome = handle
                .apply_patch(Patch::MoveNode {
                    node_id: 2,
                    position: [4.0 + move_dx, 0.0, 0.0],
                })
                .expect("move");
            session.frames.push(RecordedFrame {
                dt_ms: 7,
                event: RecordedEvent::ModelPatch {
                    patch: outcome.applied,
                    dirty: outcome.dirty,
                    post_hash: handle.model_hash().to_owned(),
                },
            });
            let mut props = BTreeMap::new();
            props.insert("n_nodes".to_owned(), serde_json::json!(2u32));
            let frames = vec![
                RecordedFrame {
                    dt_ms: 100,
                    event: RecordedEvent::CameraPose {
                        view: "iso".to_owned(),
                        pos_mm: [cam_x, -cam_x, cam_z],
                        target_mm: [0, 0, cam_z / 2],
                    },
                },
                RecordedFrame {
                    dt_ms: 3,
                    event: RecordedEvent::PickProbe {
                        hit: seed % 2 == 0,
                        beam_id: if seed % 2 == 0 { Some(1) } else { None },
                        latency_us: latency,
                    },
                },
                RecordedFrame {
                    dt_ms: 12,
                    event: RecordedEvent::SolveTelemetry {
                        lane: "solve_model".to_owned(),
                        duration_us,
                        n_nodes: 2,
                        n_beams: 1,
                        max_eta: Some(0.5),
                        fault_kind: None,
                    },
                },
                RecordedFrame {
                    dt_ms: 1,
                    event: RecordedEvent::ProductEvent {
                        kind: "node_placed".to_owned(),
                        props,
                    },
                },
                RecordedFrame {
                    dt_ms: 2,
                    event: RecordedEvent::SanitizedLog {
                        level: "error".to_owned(),
                        message: format!("seed {seed} boom"),
                    },
                },
                RecordedFrame {
                    dt_ms: 40,
                    event: RecordedEvent::ModelKeyframe {
                        reason: "resync".to_owned(),
                        project: Box::new(handle.project().clone()),
                        model_hash: handle.model_hash().to_owned(),
                    },
                },
                RecordedFrame {
                    dt_ms: 6,
                    event: RecordedEvent::ModelPatch {
                        patch: Patch::AddLoad {
                            load_id: 0,
                            load: tip_load(force_z),
                        },
                        dirty: DirtyKind::Loads,
                        post_hash: String::new(),
                    },
                },
            ];
            session.frames.extend(frames);
            let compress = seed % 2 == 1;
            let bytes = encode_recording(&session, compress).expect("encode");
            let decoded = decode_recording(&bytes).expect("decode");
            prop_assert_eq!(decoded, session, "round trip seed {}", seed);
        }
    }
}
