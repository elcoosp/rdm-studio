//! Tauri v2 desktop shell (M18.09 — DRAFT scaffold). The command layer
//! (M18.10) registers one `#[tauri::command]` per `rdm-api` endpoint;
//! large results answer through raw binary IPC responses, progress rides
//! a `Channel` and cancellation is a `cancel` command (threat model B2).
//! This file is the documented entry point until the shell compiles on a
//! webkit2gtk-capable machine (see `Cargo.toml` note).

// The wiring below mirrors the wasm facade 1:1 and compiles only once the
// tauri dependency tree is available:
//
//   #[tauri::command]
//   fn solve(state: tauri::State<EngineState>, project_json: String)
//       -> Result<String, rdm_api::ApiFault> {
//       rdm_api::static_solve::build_solve_report_json(&project_json)
//   }
//
//   #[tauri::command]
//   fn cancel(state: tauri::State<EngineState>) { state.cancel() }
//
//   pub fn run() {
//       tauri::Builder::default()
//           .invoke_handler(tauri::generate_handler![solve, cancel])
//           .run(tauri::generate_context!())
//           .expect("tauri runtime");
//   }

fn main() {
    eprintln!(
        "rdm-desktop: draft scaffold — the tauri shell is registered in \
         apps/desktop/src-tauri and compiles once webkit2gtk-4.1 is \
         available (M18.09 verification step, docs/roadmap/M18.md)."
    );
    std::process::exit(69);
}
