import { createElement, useEffect, useRef, useState, type DependencyList, type ReactElement, type RefObject } from "react";
import * as THREE from "three";

export type SpectralCubeViewPreset = "iso" | "top-xy" | "face-xz" | "side-yz";

export interface SpectralLogoCubeProps {
  /** `"hero"` = interactive drag + gentle sway (marketing hero); `"viewcube"` = camera-synced clickable 3D ViewCube above the XYZ triad. */
  mode?: "hero" | "viewcube";
  /** Pixel dimensions (square). Defaults to 96 in hero mode, 76 in viewcube mode. */
  size?: number;
  /** Accessible title / tooltip. */
  title?: string;
  /** Optional ref updated at 60 fps with the main 3D scene camera's inverse quaternion so the ViewCube mirrors scene rotation. */
  syncQuaternionRef?: RefObject<THREE.Quaternion | null>;
  /** Currently active camera preset in `"viewcube"` mode. */
  activeView?: SpectralCubeViewPreset;
  /** Callback fired when the user clicks a face or preset on the `"viewcube"`. */
  onSelectView?: (preset: SpectralCubeViewPreset) => void;
  /** Optional callback when user drags the ViewCube to orbit the 3D scene camera (azimuthDeltaRad, polarDeltaRad). */
  onOrbitDelta?: (dAzimuth: number, dPolar: number) => void;
  /** Optional fallback image src before WebGL mounts. */
  fallbackSrc?: string;
  /** Optional test ID on the root container. */
  testId?: string;
}

function createFlatChamferedBox(
  x0: number,
  x1: number,
  y0: number,
  y1: number,
  z0: number,
  z1: number,
  b: number,
): THREE.BufferGeometry {
  const verts: number[] = [];
  const quad = (a: THREE.Vector3, c: THREE.Vector3, d: THREE.Vector3, e: THREE.Vector3) => {
    verts.push(
      a.x, a.y, a.z, c.x, c.y, c.z, d.x, d.y, d.z,
      a.x, a.y, a.z, d.x, d.y, d.z, e.x, e.y, e.z,
    );
  };
  const tri = (a: THREE.Vector3, c: THREE.Vector3, d: THREE.Vector3) => {
    verts.push(a.x, a.y, a.z, c.x, c.y, c.z, d.x, d.y, d.z);
  };
  const V = (x: number, y: number, z: number) => new THREE.Vector3(x, y, z);

  const ix0 = x0 + b;
  const ix1 = x1 - b;
  const iy0 = y0 + b;
  const iy1 = y1 - b;
  const iz0 = z0 + b;
  const iz1 = z1 - b;

  quad(V(ix0, iy0, z1), V(ix1, iy0, z1), V(ix1, iy1, z1), V(ix0, iy1, z1));
  quad(V(ix1, iy0, z0), V(ix0, iy0, z0), V(ix0, iy1, z0), V(ix1, iy1, z0));
  quad(V(x1, iy0, iz1), V(x1, iy0, iz0), V(x1, iy1, iz0), V(x1, iy1, iz1));
  quad(V(x0, iy0, iz0), V(x0, iy0, iz1), V(x0, iy1, iz1), V(x0, iy1, iz0));
  quad(V(ix0, y1, iz1), V(ix1, y1, iz1), V(ix1, y1, iz0), V(ix0, y1, iz0));
  quad(V(ix0, y0, iz0), V(ix1, y0, iz0), V(ix1, y0, iz1), V(ix0, y0, iz1));

  quad(V(ix0, iy1, z1), V(ix1, iy1, z1), V(ix1, y1, iz1), V(ix0, y1, iz1));
  quad(V(ix0, y0, iz1), V(ix1, y0, iz1), V(ix1, iy0, z1), V(ix0, iy0, z1));
  quad(V(ix1, iy0, z1), V(x1, iy0, iz1), V(x1, iy1, iz1), V(ix1, iy1, z1));
  quad(V(x0, iy0, iz1), V(ix0, iy0, z1), V(ix0, iy1, z1), V(x0, iy1, iz1));
  quad(V(ix1, iy1, z0), V(ix0, iy1, z0), V(ix0, y1, iz0), V(ix1, y1, iz0));
  quad(V(ix1, y0, iz0), V(ix0, y0, iz0), V(ix0, iy0, z0), V(ix1, iy0, z0));
  quad(V(x1, iy0, iz0), V(ix1, iy0, z0), V(ix1, iy1, z0), V(x1, iy1, iz0));
  quad(V(ix0, iy0, z0), V(x0, iy0, iz0), V(x0, iy1, iz0), V(ix0, iy1, z0));
  quad(V(x1, iy1, iz1), V(x1, iy1, iz0), V(ix1, y1, iz0), V(ix1, y1, iz1));
  quad(V(x0, iy1, iz0), V(x0, iy1, iz1), V(ix0, y1, iz1), V(ix0, y1, iz0));
  quad(V(x1, y0, iz1), V(x1, y0, iz0), V(x1, iy0, iz0), V(x1, iy0, iz1));
  quad(V(x0, y0, iz0), V(x0, y0, iz1), V(x0, iy0, iz1), V(x0, iy0, iz0));

  tri(V(ix1, iy1, z1), V(x1, iy1, iz1), V(ix1, y1, iz1));
  tri(V(x0, iy1, iz1), V(ix0, iy1, z1), V(ix0, y1, iz1));
  tri(V(x1, iy0, iz1), V(ix1, iy0, z1), V(ix1, y0, iz1));
  tri(V(ix0, iy0, z1), V(x0, iy0, iz1), V(ix0, y0, iz1));
  tri(V(x1, iy1, iz0), V(ix1, iy1, z0), V(ix1, y1, iz0));
  tri(V(ix0, iy1, z0), V(x0, iy1, iz0), V(ix0, y1, iz0));
  tri(V(ix1, iy0, z0), V(x1, iy0, iz0), V(ix1, y0, iz0));
  tri(V(x0, iy0, iz0), V(ix0, iy0, z0), V(ix0, y0, iz0));

  const geo = new THREE.BufferGeometry();
  geo.setAttribute("position", new THREE.Float32BufferAttribute(verts, 3));
  geo.computeVertexNormals();
  geo.computeBoundingBox();
  return geo;
}

function createExtrudedGroovedSlab(
  x0: number,
  x1: number,
  y0: number,
  y1: number,
  z0: number,
  z1: number,
  b: number,
): THREE.BufferGeometry {
  const verts: number[] = [];
  const cx = (x0 + x1) * 0.5;
  const cy = (y0 + y1) * 0.5;
  const cz = (z0 + z1) * 0.5;

  const tri = (a: THREE.Vector3, c: THREE.Vector3, d: THREE.Vector3) => {
    const e1x = c.x - a.x;
    const e1y = c.y - a.y;
    const e1z = c.z - a.z;
    const e2x = d.x - a.x;
    const e2y = d.y - a.y;
    const e2z = d.z - a.z;
    const nx = e1y * e2z - e1z * e2y;
    const ny = e1z * e2x - e1x * e2z;
    const nz = e1x * e2y - e1y * e2x;
    const mx = (a.x + c.x + d.x) / 3 - cx;
    const my = (a.y + c.y + d.y) / 3 - cy;
    const mz = (a.z + c.z + d.z) / 3 - cz;
    if (nx * mx + ny * my + nz * mz < 0) {
      const tmp = c;
      c = d;
      d = tmp;
    }
    verts.push(a.x, a.y, a.z, c.x, c.y, c.z, d.x, d.y, d.z);
  };
  const quad = (a: THREE.Vector3, c: THREE.Vector3, d: THREE.Vector3, e: THREE.Vector3) => {
    tri(a, c, d);
    tri(a, d, e);
  };
  const V = (x: number, y: number, z: number) => new THREE.Vector3(x, y, z);

  const ix0 = x0 + b;
  const ix1 = x1 - b;
  const iy0 = y0 + b;
  const iy1 = y1 - b;
  const iz0 = z0 + b;
  const iz1 = z1 - b;
  const g1 = 0.34;
  const g2 = -0.34;
  const gw = 0.052;
  const gd = 0.13;
  const gx = x1 - gd;

  const prof = new Array(
    V(x0, iy0, 0), V(ix0, y0, 0), V(ix1, y0, 0), V(x1, iy0, 0),
    V(x1, g2 - gw, 0), V(gx, g2, 0), V(x1, g2 + gw, 0),
    V(x1, g1 - gw, 0), V(gx, g1, 0), V(x1, g1 + gw, 0),
    V(x1, iy1, 0), V(ix1, y1, 0), V(ix0, y1, 0), V(x0, iy1, 0),
  );
  const inner = new Array(
    V(ix0, iy0, 0), V(ix0, iy0, 0), V(ix1, iy0, 0), V(x1, iy0, 0),
    V(x1, g2 - gw, 0), V(gx, g2, 0), V(x1, g2 + gw, 0),
    V(x1, g1 - gw, 0), V(gx, g1, 0), V(x1, g1 + gw, 0),
    V(x1, iy1, 0), V(ix1, iy1, 0), V(ix0, iy1, 0), V(ix0, iy1, 0),
  );

  for (let i = 0; i < prof.length; i++) {
    const j = (i + 1) % prof.length;
    const p0 = prof.at(i)!;
    const p1 = prof.at(j)!;
    const q0 = inner.at(i)!;
    const q1 = inner.at(j)!;
    if (Math.hypot(p1.x - p0.x, p1.y - p0.y) > 1e-5) {
      quad(V(p0.x, p0.y, iz1), V(p1.x, p1.y, iz1), V(p1.x, p1.y, iz0), V(p0.x, p0.y, iz0));
      if (Math.hypot(q0.x - p0.x, q0.y - p0.y) > 1e-5 || Math.hypot(q1.x - p1.x, q1.y - p1.y) > 1e-5) {
        quad(V(q0.x, q0.y, z1), V(q1.x, q1.y, z1), V(p1.x, p1.y, iz1), V(p0.x, p0.y, iz1));
        quad(V(p0.x, p0.y, iz0), V(p1.x, p1.y, iz0), V(q1.x, q1.y, z0), V(q0.x, q0.y, z0));
      }
    }
  }

  const bands = new Array(
    { yA: iy0, yB: g2 - gw },
    { yA: g2 + gw, yB: g1 - gw },
    { yA: g1 + gw, yB: iy1 },
  );
  for (const bd of bands) {
    quad(V(ix0, bd.yA, z1), V(x1, bd.yA, z1), V(x1, bd.yB, z1), V(ix0, bd.yB, z1));
    quad(V(x1, bd.yA, z0), V(ix0, bd.yA, z0), V(ix0, bd.yB, z0), V(x1, bd.yB, z0));
  }
  quad(V(ix0, g2 - gw, z1), V(x1, g2 - gw, z1), V(gx, g2, z1), V(ix0, g2, z1));
  quad(V(ix0, g2, z1), V(gx, g2, z1), V(x1, g2 + gw, z1), V(ix0, g2 + gw, z1));
  quad(V(ix0, g1 - gw, z1), V(x1, g1 - gw, z1), V(gx, g1, z1), V(ix0, g1, z1));
  quad(V(ix0, g1, z1), V(gx, g1, z1), V(x1, g1 + gw, z1), V(ix0, g1 + gw, z1));
  quad(V(x1, g2 - gw, z0), V(ix0, g2 - gw, z0), V(ix0, g2, z0), V(gx, g2, z0));
  quad(V(gx, g2, z0), V(ix0, g2, z0), V(ix0, g2 + gw, z0), V(x1, g2 + gw, z0));
  quad(V(x1, g1 - gw, z0), V(ix0, g1 - gw, z0), V(ix0, g1, z0), V(gx, g1, z0));
  quad(V(gx, g1, z0), V(ix0, g1, z0), V(ix0, g1 + gw, z0), V(x1, g1 + gw, z0));

  const geo = new THREE.BufferGeometry();
  geo.setAttribute("position", new THREE.Float32BufferAttribute(verts, 3));
  geo.computeVertexNormals();
  geo.computeBoundingBox();
  return geo;
}

const VIEW_BUTTONS = new Array(
  new Array("iso" as SpectralCubeViewPreset, "Iso", "Vue 3D Isométrique"),
  new Array("top-xy" as SpectralCubeViewPreset, "XY", "Vue Dessus XY"),
  new Array("face-xz" as SpectralCubeViewPreset, "XZ", "Vue Face XZ"),
  new Array("side-yz" as SpectralCubeViewPreset, "YZ", "Vue Côté YZ"),
);

/**
 * Shared optical-glass 3D spectral prism emblem (`@rdm-studio/ui/viewport`).
 * - `mode="hero"`: interactive drag-to-spin + gentle autonomous sway.
 * - `mode="viewcube"`: tracks the 3D scene camera quaternion and exposes clickable faces/presets (`Iso`, `XY`, `XZ`, `YZ`) directly above the XYZ orientation triad.
 */
export function SpectralLogoCube({
  mode = "hero",
  size,
  title,
  syncQuaternionRef,
  activeView,
  onSelectView,
  onOrbitDelta,
  fallbackSrc = "/logo-rdm-studio.png",
  testId = "spectral-logo-cube",
}: SpectralLogoCubeProps): ReactElement {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const [hoveredFace, setHoveredFace] = useState<SpectralCubeViewPreset | null>(null);
  const onSelectViewRef = useRef(onSelectView);
  onSelectViewRef.current = onSelectView;
  const activeViewRef = useRef(activeView);
  activeViewRef.current = activeView;
  const onOrbitDeltaRef = useRef(onOrbitDelta);
  onOrbitDeltaRef.current = onOrbitDelta;
  const viewcubeSpinRef = useRef<((dx: number, dy: number, active: boolean) => void) | null>(null);
  const px = size ?? (mode === "viewcube" ? 74 : 96);

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;

    const reducedMotion =
      typeof window !== "undefined" &&
      window.matchMedia?.("(prefers-reduced-motion: reduce)").matches === true;

    let renderer: THREE.WebGLRenderer;
    try {
      renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
    } catch {
      return;
    }

    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    renderer.setClearColor(0xffffff, 0);
    renderer.domElement.style.position = "absolute";
    renderer.domElement.style.inset = "0";
    renderer.domElement.style.display = "block";
    renderer.domElement.style.width = "100%";
    renderer.domElement.style.height = "100%";
    renderer.domElement.style.cursor = mode === "viewcube" ? "pointer" : "grab";
    renderer.domElement.style.touchAction = "none";
    renderer.domElement.style.opacity = "0";
    renderer.domElement.style.transition = "opacity 420ms ease-out";
    host.appendChild(renderer.domElement);

    const cam = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 60);
    cam.position.set(7, 6, 7.5);
    cam.lookAt(0, 0, 0);

    const scene = new THREE.Scene();
    const ballScene = new THREE.Scene();
    const rtSize = mode === "viewcube" ? 256 : 384;
    const rt = new THREE.WebGLRenderTarget(rtSize, rtSize, {
      minFilter: THREE.LinearFilter,
      magFilter: THREE.LinearFilter,
    });

    const uTime = { value: 0 };
    const uRes = { value: new THREE.Vector2(1, 1) };
    const uTex = { value: rt.texture };

    const BALL_R = 1.38;
    const ballMat = new THREE.ShaderMaterial({
      uniforms: { uTime, uR: { value: BALL_R } },
      vertexShader: `
        varying vec3 vView, vCenter, vObj;
        void main() {
          vObj = position;
          vec4 mv = modelViewMatrix * vec4(position, 1.0);
          vView = mv.xyz;
          vCenter = (modelViewMatrix * vec4(0.0, 0.0, 0.0, 1.0)).xyz;
          gl_Position = projectionMatrix * mv;
        }
      `,
      fragmentShader: `
        precision highp float;
        varying vec3 vView, vCenter, vObj;
        uniform float uTime, uR;
        vec3 ramp(float t) {
          vec3 c0 = vec3(1.00, 0.32, 0.50);
          vec3 c1 = vec3(1.00, 0.58, 0.18);
          vec3 c2 = vec3(1.00, 0.92, 0.22);
          vec3 c3 = vec3(0.20, 0.92, 0.44);
          vec3 c4 = vec3(0.12, 0.84, 1.00);
          vec3 c5 = vec3(0.32, 0.46, 1.00);
          vec3 c6 = vec3(0.76, 0.48, 1.00);
          t = clamp(t, 0.0, 1.0) * 6.0;
          if (t < 1.0) return mix(c0, c1, t);
          if (t < 2.0) return mix(c1, c2, t - 1.0);
          if (t < 3.0) return mix(c2, c3, t - 2.0);
          if (t < 4.0) return mix(c3, c4, t - 3.0);
          if (t < 5.0) return mix(c4, c5, t - 4.0);
          return mix(c5, c6, t - 5.0);
        }
        void main() {
          vec2 q = (vView.xy - vCenter.xy) / uR;
          vec3 p = vObj / uR;
          float warp = 0.070 * sin(p.x * 3.0 + p.y * 2.0 + uTime * 0.7)
          + 0.050 * sin(p.y * 4.0 - p.z * 3.0 - uTime * 0.6)
          + 0.040 * sin(p.z * 5.0 + p.x * 2.0 + uTime * 0.9);
          float d = length(q) + warp - 0.05 * sin(uTime * 1.1);
          float t = d * 1.05 + 0.08 * sin(d * 14.0 - uTime * 1.6) * smoothstep(0.2, 0.9, d);
          vec3 col = ramp(t);
          col = mix(col, ramp(fract(d * 2.2 + 0.1 - uTime * 0.03)), 0.22 * smoothstep(0.3, 0.9, d));
          col = mix(col, vec3(1.0, 0.96, 0.94), 0.30 * exp(-d * d * 8.5) * (0.6 + 0.4 * sin(uTime * 2.0)));
          float a = smoothstep(1.04, 0.46, d) * 0.98;
          gl_FragColor = vec4(col * a, a);
        }
      `,
      transparent: true,
      depthWrite: false,
      depthTest: false,
      blending: THREE.CustomBlending,
      blendEquation: THREE.AddEquation,
      blendSrc: THREE.OneFactor,
      blendDst: THREE.OneMinusSrcAlphaFactor,
    });

    const ballGroup = new THREE.Group();
    ballScene.add(ballGroup);
    const ballGeo = new THREE.SphereGeometry(BALL_R, 40, 30);
    const ball = new THREE.Mesh(ballGeo, ballMat);
    ballGroup.add(ball);

    const VERT = `varying vec3 vP, vNv, vNo; void main() { vP = position; vNo = normalize(normal); vNv = normalize(normalMatrix * normal); gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`;
    const FRAG = `precision highp float; varying vec3 vP, vNv, vNo; uniform vec3 uMin, uMax; uniform float uFrost, uBack, uTime; uniform sampler2D uTex; uniform vec2 uRes; float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); } void main() { vec2 uv = gl_FragCoord.xy / uRes; vec3 N = normalize(vNv); if (!gl_FrontFacing) N = -N; vec3 No = normalize(vNo); if (!gl_FrontFacing) No = -No; vec3 absNo = abs(No); float maxAxis = max(absNo.x, max(absNo.y, absNo.z)); float isBevel = smoothstep(0.95, 0.72, maxAxis); vec2 refr = N.xy * (uBack > 0.5 ? -0.024 : 0.048) + 0.010 * (1.0 - uFrost) * vec2( sin(vP.y * 7.0 + uTime * 0.6 + N.x * 3.0), cos(vP.z * 6.0 - uTime * 0.5 + N.y * 3.0) ); float rad = mix(0.006, 0.068, uFrost); vec2 asp = vec2(uRes.y / uRes.x, 1.0); float j = hash(gl_FragCoord.xy) * 6.2832; vec3 acc = vec3(0.0); for (int i = 0; i < 14; i++) { float fi = float(i); float r = sqrt((fi + 0.5) / 14.0) * rad; float an = fi * 2.399963 + j; acc += texture2D(uTex, uv + refr + vec2(cos(an), sin(an)) * r * asp).rgb; } vec3 tex = acc / 14.0; vec2 dv = N.xy * 0.038 * (0.35 + 0.65 * isBevel); vec3 disp = vec3( texture2D(uTex, uv + refr + dv).r, texture2D(uTex, uv + refr).g, texture2D(uTex, uv + refr - dv).b ); tex = mix(tex, disp, 0.38 + isBevel * 0.55); float diff = 0.85 + 0.16 * dot(No, normalize(vec3(-0.35, 0.85, 0.48))); vec3 col = tex * vec3(0.88, 0.915, 0.965) * diff; col = mix(col, vec3(0.84, 0.88, 0.935) * diff, uFrost * 0.46); float streak = pow(max(0.0, sin((vP.y * 2.4 + vP.z * 1.9 + N.x * 2.5) * 3.2 + uTime * 0.15)), 14.0) * 0.24 * (1.0 - uFrost); float spec = pow(max(dot(reflect(-normalize(vec3(-0.4, 0.8, 0.6)), N), vec3(0.0, 0.0, 1.0)), 0.0), 30.0) * 0.42; col += streak + spec; float rimShade = isBevel * smoothstep(0.0, 0.7, -No.z + No.x * 0.4); col = mix(col, vec3(0.68, 0.74, 0.82), rimShade * 0.32); col = mix(col, vec3(0.96, 0.98, 1.0), isBevel * (1.0 - rimShade) * 0.48); col += (hash(gl_FragCoord.xy + 7.0) - 0.5) * 0.015; float al = (uBack > 0.5) ? 0.35 : (0.78 + 0.15 * uFrost); gl_FragColor = vec4(col * al, al); }`;

    const slabs = new Array(
      { x0: -1.00, x1: -0.45, y0: -1.00, y1: 1.00, z0: -1.00, z1: 1.00, frost: 0.74, grooved: false },
      { x0: -0.35, x1: 0.35, y0: -1.00, y1: 1.00, z0: -1.00, z1: 1.00, frost: 0.16, grooved: false },
      { x0: 0.45, x1: 1.00, y0: -1.00, y1: 1.00, z0: -1.00, z1: 1.00, frost: 0.44, grooved: true },
    );

    const group = new THREE.Group();
    scene.add(group);
    const meshes: THREE.Mesh[] = new Array();
    const geos: THREE.BufferGeometry[] = new Array(ballGeo);
    const mats: THREE.ShaderMaterial[] = new Array(ballMat);

    for (const slab of slabs) {
      const g = slab.grooved
        ? createExtrudedGroovedSlab(slab.x0, slab.x1, slab.y0, slab.y1, slab.z0, slab.z1, 0.068)
        : createFlatChamferedBox(slab.x0, slab.x1, slab.y0, slab.y1, slab.z0, slab.z1, 0.068);
      geos.push(g);
      for (const back of new Array(1, 0)) {
        const m = new THREE.ShaderMaterial({
          vertexShader: VERT,
          fragmentShader: FRAG,
          uniforms: {
            uMin: { value: new THREE.Vector3(slab.x0, slab.y0, slab.z0) },
            uMax: { value: new THREE.Vector3(slab.x1, slab.y1, slab.z1) },
            uFrost: { value: slab.frost },
            uBack: { value: back },
            uTime,
            uTex,
            uRes,
          },
          transparent: true,
          depthWrite: false,
          depthTest: false,
          blending: THREE.CustomBlending,
          blendEquation: THREE.AddEquation,
          blendSrc: THREE.OneFactor,
          blendDst: THREE.OneMinusSrcAlphaFactor,
          side: back ? THREE.BackSide : THREE.FrontSide,
        });
        mats.push(m);
        const mesh = new THREE.Mesh(g, m);
        mesh.userData.back = back;
        group.add(mesh);
        meshes.push(mesh);
      }
    }

    const pickGeo = new THREE.BoxGeometry(2.05, 2.05, 2.05);
    const pickMat = new THREE.MeshBasicMaterial({ visible: false });
    const pickBox = new THREE.Mesh(pickGeo, pickMat);
    group.add(pickBox);
    geos.push(pickGeo);

    const raycaster = new THREE.Raycaster();
    const pointerNdc = new THREE.Vector2();
    const userQ = new THREE.Quaternion();
    const swayQ = new THREE.Quaternion();
    const X = new THREE.Vector3(1, 0, 0);
    const Y = new THREE.Vector3(0, 1, 0);
    const q1 = new THREE.Quaternion();
    const q2 = new THREE.Quaternion();
    let dragging = false;
    let downX = 0;
    let downY = 0;
    let lx = 0;
    let ly = 0;
    let vx = 0;
    let vy = 0;
    const el = renderer.domElement;

    const spin = (dx: number, dy: number) => {
      q1.setFromAxisAngle(Y, dx);
      q2.setFromAxisAngle(X, dy);
      userQ.premultiply(q1).premultiply(q2);
    };
    viewcubeSpinRef.current = (dx: number, dy: number, active: boolean) => {
      dragging = active;
      if (active) {
        spin(dx, dy);
      }
    };

    const onDown = (e: PointerEvent) => {
      dragging = true;
      downX = e.clientX;
      downY = e.clientY;
      lx = e.clientX;
      ly = e.clientY;
      if (mode === "hero") {
        el.style.cursor = "grabbing";
      }
      el.setPointerCapture(e.pointerId);
    };
    const onMove = (e: PointerEvent) => {
      if (!dragging || mode !== "hero") return;

vx = (e.clientX - lx) * 0.01;
vy = (e.clientY - ly) * 0.01;
lx = e.clientX;
ly = e.clientY;
spin(vx, vy);
};
const onUp = (e: PointerEvent) => {
  const moved = Math.hypot(e.clientX - downX, e.clientY - downY);
  dragging = false;
  if (mode === "hero") {
    el.style.cursor = "grab";
    return;
  }
  if (moved < 6 && onSelectViewRef.current) {
    const rect = el.getBoundingClientRect();
    pointerNdc.x = ((e.clientX - rect.left) / rect.width) * 2 - 1;
    pointerNdc.y = -((e.clientY - rect.top) / rect.height) * 2 + 1;
    raycaster.setFromCamera(pointerNdc, cam);
    const hits = raycaster.intersectObject(pickBox, false);
    const hit = hits.at(0);
    if (hit && hit.face) {
      const n = hit.face.normal;
      if (Math.abs(n.z) > 0.7) {
        onSelectViewRef.current?.("top-xy");
      } else if (Math.abs(n.y) > 0.7) {
        onSelectViewRef.current?.("face-xz");
      } else if (Math.abs(n.x) > 0.7) {
        onSelectViewRef.current?.("side-yz");
      } else {
        onSelectViewRef.current?.("iso");
      }
    } else {
      onSelectViewRef.current?.("iso");
    }
  }
};
const onDbl = () => {
  if (mode === "viewcube") {
    onSelectViewRef.current?.("iso");
    return;
  }
  userQ.identity();
  vx = 0;
  vy = 0;
};
el.addEventListener("pointerdown", onDown);
el.addEventListener("pointermove", onMove);
el.addEventListener("pointerup", onUp);
el.addEventListener("pointercancel", onUp);
el.addEventListener("dblclick", onDbl);
const resize = () => {
  const rect = host.getBoundingClientRect();
  const w = Math.max(1, Math.round(rect.width));
  const h = Math.max(1, Math.round(rect.height));
  const a = w / h;
  const s = 1.92;
  renderer.setSize(w, h, false);
  const db = renderer.getDrawingBufferSize(new THREE.Vector2());
  rt.setSize(db.x, db.y);
  uRes.value.copy(db);
  if (a >= 1) {
    cam.left = -s * a;
    cam.right = s * a;
    cam.top = s;
    cam.bottom = -s;
  } else {
    cam.left = -s;
    cam.right = s;
    cam.top = s / a;
    cam.bottom = -s / a;
  }
  cam.updateProjectionMatrix();
};
const ro = new ResizeObserver(resize);
ro.observe(host);
resize();
const timer = new THREE.Timer();
const v = new THREE.Vector3();
const inv = new THREE.Matrix4();
const defaultIsoQuat = new THREE.Quaternion().setFromEuler(new THREE.Euler(0.55, -0.72, 0.0, "YXZ"));
    const topXyQuat = new THREE.Quaternion().setFromEuler(new THREE.Euler(Math.PI / 2, 0, 0, "YXZ"));
    const faceXzQuat = new THREE.Quaternion().setFromEuler(new THREE.Euler(0, 0, 0, "YXZ"));
    const sideYzQuat = new THREE.Quaternion().setFromEuler(new THREE.Euler(0, -Math.PI / 2, 0, "YXZ"));
    const targetQuat = defaultIsoQuat.clone();
let rafId = 0;
let disposed = false;
let firstFrame = true;
const loop = () => {
  if (disposed) return;
  timer.update();
  const dt = timer.getDelta();
  if (!reducedMotion) {
    uTime.value += dt;
  }
  const t = uTime.value;

      if (mode === "viewcube") {
        if (!dragging) {
          userQ.slerp(new THREE.Quaternion(), 0.14);
        }
        group.quaternion.copy(userQ);
      } else {
        if (!dragging) {
          spin(vx, vy);
          vx *= 0.95;
          vy *= 0.95;
        }
        const swayAngle = reducedMotion ? 0 : Math.sin(t * 0.45) * 0.22;
        swayQ.setFromAxisAngle(Y, swayAngle);
        group.quaternion.copy(swayQ).multiply(userQ);
      }

      ballGroup.quaternion.copy(group.quaternion);
      ball.position.set(
        0.08 + 0.12 * Math.sin(t * 0.5),
        0.04 + 0.10 * Math.sin(t * 0.7 + 1.0),
        0.06 + 0.12 * Math.sin(t * 0.4 + 2.0),
      );
      ball.rotation.set(t * 0.3, t * 0.4, t * 0.2);

      group.updateMatrixWorld(true);
      cam.updateMatrixWorld(true);
      inv.copy(cam.matrixWorld).invert();
      for (const m of meshes) {
        m.geometry.boundingBox?.getCenter(v);
        v.applyMatrix4(group.matrixWorld).applyMatrix4(inv);
        const k = Math.max(-300, Math.min(300, (v.z * 40) | 0));
        m.renderOrder = (m.userData.back ? -1000 : 0) + k;
      }

      renderer.setRenderTarget(rt);
      renderer.setClearColor(0xffffff, 1);
      renderer.clear();
      renderer.render(ballScene, cam);
      renderer.setRenderTarget(null);
      renderer.setClearColor(0xffffff, 0);
      renderer.clear();
      renderer.render(scene, cam);

      if (firstFrame) {
        firstFrame = false;
        el.style.opacity = "1";
        requestAnimationFrame(() => {
          renderer.domElement.style.opacity = "1";
          document.getElementById("hero-ssr-logo")?.style.setProperty("opacity", "0");
        });
      }
      rafId = requestAnimationFrame(loop);
    };
    loop();

    return () => {
      disposed = true;
      cancelAnimationFrame(rafId);
      ro.disconnect();
      el.removeEventListener("pointerdown", onDown);
      el.removeEventListener("pointermove", onMove);
      el.removeEventListener("pointerup", onUp);
      el.removeEventListener("pointercancel", onUp);
      el.removeEventListener("dblclick", onDbl);
      for (const g of geos) g.dispose();
      for (const m of mats) m.dispose();
      pickMat.dispose();
      rt.dispose();
      renderer.dispose();
      if (el.parentNode === host) host.removeChild(el);
    };
  }, new Array(mode) as DependencyList);

  if (mode === "viewcube") {
    const highlighted = hoveredFace ?? activeView ?? "iso";
    const selectFace = (preset: SpectralCubeViewPreset) => {
      onSelectViewRef.current?.(preset);
    };
    const faceLabel =
      highlighted === "top-xy"
        ? "XY · Dessus"
        : highlighted === "face-xz"
          ? "XZ · Face"
          : highlighted === "side-yz"
            ? "YZ · Côté"
            : "3D · Iso";

    let dragStart: { x: number; y: number; lx: number; ly: number; moved: boolean; preset: SpectralCubeViewPreset } | null = null;

    const handlePointerDown = (preset: SpectralCubeViewPreset) => (e: React.PointerEvent<SVGElement>) => {
      e.currentTarget.setPointerCapture(e.pointerId);
      dragStart = { x: e.clientX, y: e.clientY, lx: e.clientX, ly: e.clientY, moved: false, preset };
    };

    const handlePointerMove = (e: React.PointerEvent<SVGElement>) => {
      if (!dragStart) return;
      const dx = e.clientX - dragStart.lx;
      const dy = e.clientY - dragStart.ly;
      dragStart.lx = e.clientX;
      dragStart.ly = e.clientY;
      if (Math.hypot(e.clientX - dragStart.x, e.clientY - dragStart.y) >= 4) {
        dragStart.moved = true;
        viewcubeSpinRef.current?.(dx * 0.014, dy * 0.014, true);
        onOrbitDeltaRef.current?.(-dx * 0.012, -dy * 0.012);
      }
    };

    const handlePointerUp = (e: React.PointerEvent<SVGElement>) => {
      if (!dragStart) return;
      const { moved, preset } = dragStart;
      dragStart = null;
      viewcubeSpinRef.current?.(0, 0, false);
      if (!moved) {
        selectFace(preset);
      }
      void e;
    };

    return createElement(
      "div",
      {
        className: "relative mb-1.5 flex flex-col items-center select-none",
        "data-testid": testId,
      },
      hoveredFace !== null
        ? createElement(
            "span",
            {
              className:
                "font-data pointer-events-none absolute -top-5 left-1/2 z-30 -translate-x-1/2 whitespace-nowrap rounded border border-hairline bg-panel/95 px-1.5 py-0.5 text-[9.5px] font-semibold text-accent shadow-xs",
            },
            faceLabel,
          )
        : null,
      createElement(
        "div",
        {
          style: { width: px, height: px },
          className:
            "relative overflow-visible select-none drop-shadow-[0_6px_14px_rgba(15,23,42,0.18)]",
        },
        createElement("div", {
          ref: hostRef,
          className: "pointer-events-none absolute inset-0 h-full w-full",
        }),
        createElement(
          "svg",
          {
            viewBox: "0 0 100 100",
            className: "absolute inset-0 h-full w-full overflow-visible outline-none",
            role: "group",
            "aria-label": "Sélecteur de vue 3D",
          },
          createElement("polygon", {
            points: "50,11 86,31 50,51 14,31",
            "data-testid": "view-top-xy",
            role: "button",
            tabIndex: -1,
            "aria-label": "Vue Dessus XY",
            fill: highlighted === "top-xy" ? "rgba(29, 78, 216, 0.20)" : "transparent",
            stroke: highlighted === "top-xy" ? "rgba(29, 78, 216, 0.75)" : "transparent",
            strokeWidth: highlighted === "top-xy" ? 1.5 : 0,
            strokeLinejoin: "round",
            className: "cursor-grab outline-none focus:outline-none active:cursor-grabbing transition-colors duration-150",
            onPointerEnter: () => setHoveredFace("top-xy"),
            onPointerLeave: () => setHoveredFace(null),
            onPointerDown: handlePointerDown("top-xy"),
            onPointerMove: handlePointerMove,
            onPointerUp: handlePointerUp,
          }),
          createElement("polygon", {
            points: "14,31 50,51 50,90 14,70",
            "data-testid": "view-face-xz",
            role: "button",
            tabIndex: -1,
            "aria-label": "Vue Face XZ",
            fill: highlighted === "face-xz" ? "rgba(29, 78, 216, 0.20)" : "transparent",
            stroke: highlighted === "face-xz" ? "rgba(29, 78, 216, 0.75)" : "transparent",
            strokeWidth: highlighted === "face-xz" ? 1.5 : 0,
            strokeLinejoin: "round",
            className: "cursor-grab outline-none focus:outline-none active:cursor-grabbing transition-colors duration-150",
            onPointerEnter: () => setHoveredFace("face-xz"),
            onPointerLeave: () => setHoveredFace(null),
            onPointerDown: handlePointerDown("face-xz"),
            onPointerMove: handlePointerMove,
            onPointerUp: handlePointerUp,
          }),
          createElement("polygon", {
            points: "50,51 86,31 86,70 50,90",
            "data-testid": "view-side-yz",
            role: "button",
            tabIndex: -1,
            "aria-label": "Vue Côté YZ",
            fill: highlighted === "side-yz" ? "rgba(29, 78, 216, 0.20)" : "transparent",
            stroke: highlighted === "side-yz" ? "rgba(29, 78, 216, 0.75)" : "transparent",
            strokeWidth: highlighted === "side-yz" ? 1.5 : 0,
            strokeLinejoin: "round",
            className: "cursor-grab outline-none focus:outline-none active:cursor-grabbing transition-colors duration-150",
            onPointerEnter: () => setHoveredFace("side-yz"),
            onPointerLeave: () => setHoveredFace(null),
            onPointerDown: handlePointerDown("side-yz"),
            onPointerMove: handlePointerMove,
            onPointerUp: handlePointerUp,
          }),
          createElement("circle", {
            cx: 50,
            cy: 51,
            r: 11,
            "data-testid": "view-iso",
            role: "button",
            tabIndex: -1,
            "aria-label": "Vue 3D Isométrique",
            fill: highlighted === "iso" ? "rgba(29, 78, 216, 0.25)" : "rgba(255, 255, 255, 0.01)",
            stroke: highlighted === "iso" ? "rgba(29, 78, 216, 0.75)" : "transparent",
            strokeWidth: highlighted === "iso" ? 1.5 : 0,
            className: "cursor-grab outline-none focus:outline-none active:cursor-grabbing transition-colors duration-150",
            onPointerEnter: () => setHoveredFace("iso"),
            onPointerLeave: () => setHoveredFace(null),
            onPointerDown: handlePointerDown("iso"),
            onPointerMove: handlePointerMove,
            onPointerUp: handlePointerUp,
          }),
        ),
      ),
    );
  }

  return createElement(
    "div",
    {
      ref: hostRef,
      "data-testid": testId,
      role: "img",
      "aria-label": "RDM Studio",
      title: title ?? "Glisser pour pivoter · Double-clic pour réinitialiser",
      style: {
        position: "relative",
        width: px,
        height: px,
        overflow: "hidden",
      },
      className: "relative h-full w-full select-none",
    },
    createElement("img", {
      src: fallbackSrc,
      alt: "",
      "aria-hidden": true,
      width: px,
      height: px,
      loading: "eager",
      decoding: "sync",
      fetchPriority: "high",
      style: { opacity: 0 },
      className:
        "pointer-events-none absolute inset-0 h-full w-full object-contain transition-opacity duration-500 ease-out",
    }),
  );
}
