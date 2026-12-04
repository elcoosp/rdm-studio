
import { FileDropzone } from "../../interior/FileDropzone";

export default { title: "Interior/FileDropzone", component: FileDropzone, tags: ["autodocs"] };

export const DxfImport = {
  args: {
    accept: ".dxf",
    label: "Glissez un fichier",
    hint: "DXF / STEP",
    extension: ".dxf",
    onFile: () => {},
    testId: "cad-drop",
  },
};

export const Compact = {
  args: {
    variant: "compact",
    label: "Importer un CSV",
    onFile: () => {},
  },
};
