export { StarterKitEmail, templateHint } from "./StarterKitEmail";
export { BetSampleNoteEmail } from "./BetSampleNoteEmail";
export { ProductDiscoveryEmail } from "./ProductDiscoveryEmail";
export { ProLicenseEmail } from "./ProLicenseEmail";
export * from "./_components/EmailPrimitives";
export * from "./_components/EmailLayout";
// The rendering pipeline is Hyper Elements': callers render the template
// element trees with the same `render()` the templates are validated with.
export { render, validate, formatDiagnostics, ElementsError } from "@hyper-elements/react";
