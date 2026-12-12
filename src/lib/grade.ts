/** The picture preview. It runs the same shader file the game does, translated to the browser's shader language. */
import hlsl from "../../shaders/grade.hlsli?raw";
import type { Look } from "./types";

const FIELDS = ["exposure", "contrast", "brightness", "saturation", "vibrance", "gamma", "highlights", "shadows", "temperature", "tint", "sharpening"] as const;

/** HLSL to GLSL for the simple expressions that file keeps to. */
export function translate(source: string): string {
  return source
    .replace(/#ifndef VT_GRADE_DECLARED[\s\S]*?#endif/, "")
    .replace(/\bstatic const\b/g, "const")
    .replace(/\bfloat([234])\b/g, "vec$1")
    .replace(/\buint([234])\b/g, "uvec$1")
    .replace(/\bsaturate\(/g, "vt_saturate(")
    .replace(/\bpow\(/g, "vt_pow(")
    .replace(/\blerp\(/g, "mix(")
    .replace(/\bfrac\(/g, "fract(");
}

const FRAGMENT = `#version 300 es
precision highp float;
precision highp int;
uniform sampler2D vt_src;
uniform uvec2 vt_size;
uniform uint vt_space;
uniform float vt_compare, vt_white, vt_peak, vt_rolloff, vt_black, ${FIELDS.map((f) => `vt_${f}`).join(", ")};
out vec4 vt_out;
float vt_saturate(float v) { return clamp(v, 0.0, 1.0); }
vec3 vt_saturate(vec3 v) { return clamp(v, 0.0, 1.0); }
float vt_pow(float v, float e) { return pow(v, e); }
vec3 vt_pow(vec3 v, float e) { return pow(v, vec3(e)); }
${translate(hlsl)}
in vec2 vt_uv;
vec3 at(vec2 d) { return texture(vt_src, vt_uv + d / vec2(vt_size)).rgb; }
void main() {
  vec3 c = at(vec2(0.0));
  if (vt_uv.x >= vt_compare) {
    if (vt_sharpening > 0.0) c = vt_sharpen(c, at(vec2(0.0, -1.0)), at(vec2(0.0, 1.0)), at(vec2(-1.0, 0.0)), at(vec2(1.0, 0.0)));
    c = vt_grade(c, vt_space);
  }
  vt_out = vec4(c, 1.0);
}`;
const VERTEX = `#version 300 es
out vec2 vt_uv;
uniform float vt_flip;
void main() {
  vec2 p = vec2(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0);
  vt_uv = vec2(p.x * 0.5 + 0.5, vt_flip * p.y * -0.5 + 0.5);
  gl_Position = vec4(p, 0.0, 1.0);
}`;

export interface Histogram { red: number[]; green: number[]; blue: number[]; light: number[]; dark: number; blown: number }
const SMALL = [256, 144] as const;

export class Preview {
  private gl: WebGL2RenderingContext;
  private program: WebGLProgram;
  private places = new Map<string, WebGLUniformLocation | null>();
  private small: WebGLFramebuffer;

  constructor(readonly canvas: HTMLCanvasElement) {
    const gl = canvas.getContext("webgl2", { alpha: false, antialias: false, preserveDrawingBuffer: true });
    if (!gl) throw new Error("This PC's web view cannot draw the preview (WebGL 2 is off).");
    this.gl = gl;
    this.program = gl.createProgram()!;
    for (const [kind, text] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
      const shader = gl.createShader(kind)!;
      gl.shaderSource(shader, text);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS) && !gl.isContextLost()) throw new Error(`The preview could not start: ${gl.getShaderInfoLog(shader)}`);
      gl.attachShader(this.program, shader);
    }
    gl.linkProgram(this.program);
    gl.useProgram(this.program);
    gl.bindVertexArray(gl.createVertexArray());
    const target = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, target);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, ...SMALL);
    this.small = gl.createFramebuffer()!;
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.small);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, target, 0);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    for (const [k, v] of [[gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE], [gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR]] as const) gl.texParameteri(gl.TEXTURE_2D, k, v);
  }

  image(source: ImageBitmap | HTMLCanvasElement | ImageData) {
    const { gl } = this;
    gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, source);
  }

  private at(name: string) {
    if (!this.places.has(name)) this.places.set(name, this.gl.getUniformLocation(this.program, `vt_${name}`));
    return this.places.get(name)!;
  }

  /** `space` is 0 for an ordinary picture and 1 for HDR10 values. */
  draw(look: Look, compare: number, space = 0) {
    const { gl } = this;
    const own = look.hdr_custom && space !== 0;
    gl.uniform1ui(this.at("space"), space);
    gl.uniform1f(this.at("compare"), look.enabled ? compare : 1);
    for (const f of FIELDS) gl.uniform1f(this.at(f), look[f]);
    gl.uniform1f(this.at("white"), own ? look.hdr_paper_white : 203);
    gl.uniform1f(this.at("peak"), own ? look.hdr_peak : 0);
    gl.uniform1f(this.at("rolloff"), own ? look.hdr_rolloff : 0.5);
    gl.uniform1f(this.at("black"), own ? look.hdr_black : 0);
    this.pass(null, this.canvas.width, this.canvas.height, 1);
  }

  private pass(target: WebGLFramebuffer | null, w: number, h: number, flip: number) {
    const { gl } = this;
    gl.bindFramebuffer(gl.FRAMEBUFFER, target);
    gl.viewport(0, 0, w, h);
    gl.uniform2ui(this.at("size"), w, h);
    gl.uniform1f(this.at("flip"), flip);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  /** Counts brightness levels of what `draw` last showed, without the compared part. */
  histogram(enabled: boolean): Histogram {
    const { gl } = this;
    const [w, h] = SMALL;
    gl.uniform1f(this.at("compare"), enabled ? 0 : 2);
    this.pass(this.small, w, h, -1);
    const px = new Uint8Array(w * h * 4);
    gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    const out: Histogram = { red: Array(64).fill(0), green: Array(64).fill(0), blue: Array(64).fill(0), light: Array(64).fill(0), dark: 0, blown: 0 };
    for (let i = 0; i < px.length; i += 4) {
      const [r, g, b] = [px[i], px[i + 1], px[i + 2]];
      out.red[r >> 2]++; out.green[g >> 2]++; out.blue[b >> 2]++;
      out.light[Math.min(63, Math.floor((0.2126 * r + 0.7152 * g + 0.0722 * b) / 4))]++;
      if (Math.max(r, g, b) <= 1) out.dark++;
      if (Math.min(r, g, b) >= 254) out.blown++;
    }
    out.dark /= w * h;
    out.blown /= w * h;
    return out;
  }

  pixel(x: number, y: number): [number, number, number] {
    const px = new Uint8Array(4);
    this.gl.readPixels(x, this.canvas.height - 1 - y, 1, 1, this.gl.RGBA, this.gl.UNSIGNED_BYTE, px);
    return [px[0], px[1], px[2]];
  }

  close() {
    this.gl.getExtension("WEBGL_lose_context")?.loseContext();
  }
}

/** Brightness in and out on an HDR display, in nits. Matches `tone` in crates/vi-core/src/grade.rs. */
export function tone(nits: number, look: Pick<Look, "hdr_peak" | "hdr_rolloff" | "hdr_black">): number {
  let to = nits;
  if (look.hdr_black > 0) {
    const lift = 0.5 * look.hdr_black;
    to = Math.max(0, to - lift * Math.exp(-to / (4 * lift)));
  }
  const knee = look.hdr_peak * Math.min(look.hdr_rolloff, 0.98);
  return to > knee ? knee + (look.hdr_peak - knee) * (1 - Math.exp(-(to - knee) / (look.hdr_peak - knee))) : to;
}
export function nitsToPq(n: number): number {
  const y = Math.min(1, Math.max(0, n / 10000)) ** 0.1593017578125;
  return ((0.8359375 + 18.8515625 * y) / (1 + 18.6875 * y)) ** 78.84375;
}
export function pqToNits(e: number): number {
  const p = Math.min(1, Math.max(0, e)) ** (1 / 78.84375);
  return 10000 * (Math.max(0, p - 0.8359375) / (18.8515625 - 18.6875 * p)) ** (1 / 0.1593017578125);
}
