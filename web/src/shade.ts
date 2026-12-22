const VERTEX = `#version 300 es
void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0, 1); }`
const INKS = `#version 300 es
precision highp float;
uniform sampler2D cmy, k, lut;
uniform float n;
uniform vec4 on;
out vec4 color;
vec4 at(vec2 p) { return texture(lut, p / vec2(textureSize(lut, 0))); }
void main() {
  ivec2 p = ivec2(gl_FragCoord.x, float(textureSize(cmy, 0).y) - gl_FragCoord.y);
  vec4 a = texelFetch(cmy, p, 0);
  if (a.a == 0.0) { color = vec4(0); return; }
  vec3 c = (1.0 - a.rgb / a.a) * on.rgb * (n - 1.0);
  float black = (1.0 - texelFetch(k, p, 0).r / a.a) * on.a * (n - 1.0);
  float m = min(floor(c.g), n - 2.0);
  float b = min(floor(black), n - 2.0);
  vec2 q = vec2(c.r + 0.5 + n * m, c.b + 0.5 + n * b);
  vec4 s = mix(mix(at(q), at(q + vec2(n, 0)), c.g - m), mix(at(q + vec2(0, n)), at(q + vec2(n, n)), c.g - m), black - b);
  color = vec4(s.rgb * a.a, a.a);
}`
const IMAGE = `#version 300 es
precision highp float;
uniform sampler2D image, separation;
uniform vec3 adjust;
uniform float n;
uniform float plate;
out vec4 color;
vec4 at(vec3 i) {
  ivec2 p = ivec2(i.r + n * i.g, i.b);
  return vec4(texelFetch(separation, p, 0).rgb, texelFetch(separation, p + ivec2(0, n), 0).r);
}
void main() {
  vec4 c = texelFetch(image, ivec2(gl_FragCoord.x, float(textureSize(image, 0).y) - gl_FragCoord.y), 0);
  if (c.a == 0.0) { color = vec4(0); return; }
  vec3 v = clamp(adjust.x * c.rgb / c.a - adjust.y * dot(c.rgb / c.a, vec3(0.2126, 0.7152, 0.0722)) + adjust.z, 0.0, 1.0);
  if (plate == 0.0) { color = vec4(v * c.a, c.a); return; }
  vec3 q = v * (n - 1.0);
  vec3 i = min(floor(q), n - 2.0);
  vec3 f = q - i;
  vec3 a = f.r >= f.g ? (f.r >= f.b ? vec3(1, 0, 0) : vec3(0, 0, 1)) : (f.g >= f.b ? vec3(0, 1, 0) : vec3(0, 0, 1));
  vec3 b = a + (f.r >= f.g ? (f.g >= f.b ? vec3(0, 1, 0) : (f.r >= f.b ? vec3(0, 0, 1) : vec3(1, 0, 0))) : (f.r >= f.b ? vec3(1, 0, 0) : (f.g >= f.b ? vec3(0, 0, 1) : vec3(0, 1, 0))));
  float x = dot(f, a), y = dot(f, b - a), z = dot(f, 1.0 - b);
  vec4 ink = at(i) * (1.0 - x) + at(i + a) * (x - y) + at(i + b) * (y - z) + at(i + 1.0) * z;
  color = vec4((1.0 - (plate == 1.0 ? ink.rgb : ink.aaa)) * c.a, c.a);
}`

type Source = TexImageSource | { width: number; height: number; pixels: Uint8Array }
type Gl = { gl: WebGL2RenderingContext; programs: Map<string, WebGLProgram> }
let shared: Gl | undefined

function context() {
  if (shared && !shared.gl.isContextLost()) return shared
  const gl = new OffscreenCanvas(1, 1).getContext('webgl2', { premultipliedAlpha: true, antialias: false, depth: false })
  return (shared = gl ? { gl, programs: new Map() } : undefined)
}

let works: boolean | undefined
export const shades = () => (works ??= !!context())

function program({ gl, programs }: Gl, fragment: string) {
  let p = programs.get(fragment)
  if (p) return p
  p = gl.createProgram()
  for (const [type, source] of [
    [gl.VERTEX_SHADER, VERTEX],
    [gl.FRAGMENT_SHADER, fragment],
  ] as const) {
    const s = gl.createShader(type)!
    gl.shaderSource(s, source)
    gl.compileShader(s)
    gl.attachShader(p, s)
  }
  gl.linkProgram(p)
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p) ?? 'shader')
  programs.set(fragment, p)
  return p
}

function run(fragment: string, width: number, height: number, textures: Record<string, [Source, 'linear' | 'nearest']>, uniforms: Record<string, number[]>) {
  const g = context()
  if (!g) throw new Error('WebGL 2 is not available')
  const { gl } = g
  const p = program(g, fragment)
  ;[gl.canvas.width, gl.canvas.height] = [width, height]
  gl.viewport(0, 0, width, height)
  gl.useProgram(p)
  const made = Object.entries(textures).map(([name, [source, filter]], unit) => {
    const t = gl.createTexture()
    gl.activeTexture(gl.TEXTURE0 + unit)
    gl.bindTexture(gl.TEXTURE_2D, t)
    const data = 'pixels' in source
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, !data)
    if (data) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, source.width, source.height, 0, gl.RGBA, gl.UNSIGNED_BYTE, source.pixels)
    else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source)
    const f = filter === 'linear' ? gl.LINEAR : gl.NEAREST
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, f)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, f)
    for (const w of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, w, gl.CLAMP_TO_EDGE)
    gl.uniform1i(gl.getUniformLocation(p, name), unit)
    return t
  })
  for (const [name, v] of Object.entries(uniforms)) {
    const at = gl.getUniformLocation(p, name)
    if (v.length === 1) gl.uniform1f(at, v[0] ?? 0)
    else if (v.length === 3) gl.uniform3fv(at, v)
    else gl.uniform4fv(at, v)
  }
  gl.drawArrays(gl.TRIANGLES, 0, 3)
  for (const t of made) gl.deleteTexture(t)
  return gl.canvas as OffscreenCanvas
}

export function inks(cmy: TexImageSource, k: TexImageSource, width: number, height: number, lut: Uint8Array, on: number) {
  const size = Math.round(Math.sqrt(lut.length / 4))
  const table = { width: size, height: size, pixels: lut }
  return run(INKS, width, height, { cmy: [cmy, 'nearest'], k: [k, 'nearest'], lut: [table, 'linear'] }, { n: [Math.round(Math.sqrt(table.width))], on: [0, 1, 2, 3].map((b) => (on >> b) & 1) })
}

export function adjust(image: ImageBitmap, separation: Uint8Array, values: number[], plate: number) {
  const n = Math.round(Math.cbrt(separation.length / 8))
  const table = { width: n * n, height: 2 * n, pixels: separation }
  return run(IMAGE, image.width, image.height, { image: [image, 'nearest'], separation: [table, 'nearest'] }, { adjust: values, n: [n], plate: [plate] }).transferToImageBitmap()
}
