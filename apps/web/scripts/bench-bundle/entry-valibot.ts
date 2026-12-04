import * as P from "../../src/schemas/project.schema";
import * as S from "../../src/schemas/searchParams.schema";
import {
  TraceNodeSchema,
  GraphDtoSchema,
  G9ViolationSchema,
} from "../../src/wasmBridge/wasmBoundary";
import {
  HandleSummarySchema,
  HandleStatsSchema,
  ReproStampSchema,
} from "../../src/wasmBridge/endpointMap";

// Retain every production validation surface (the same schemas the app parses
// .rdm files, URL search params, WASM DTOs with).
export default [
  P.ProjectFileSchema,
  P.PersistedEnvelopeSchema,
  P.StructureSchema,
  P.SurfaceSchema,
  P.SurfaceLoadSchema,
  P.SettingsSchema,
  P.LoadCaseDefSchema,
  P.GroupSchema,
  P.LevelSchema,
  S.StudioBaseSearchSchema,
  S.GeometryFullSearchSchema,
  S.LoadsFullSearchSchema,
  S.ResultsFullSearchSchema,
  S.TemplateSlug,
  TraceNodeSchema,
  GraphDtoSchema,
  G9ViolationSchema,
  HandleSummarySchema,
  HandleStatsSchema,
  ReproStampSchema,
];
