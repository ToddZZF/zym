/**
 * @file Zero-dependency WebGPU helper for `zym-wasm` sweeps.
 *
 * Zym's WGSL emitter produces a straight-line compute shader that evaluates a
 * compiled multi-output programme over an SoA point grid:
 *
 * ```wgsl
 * inputs[var * n_pts + gid]      // @binding(0) read
 * outputs[out * n_pts + gid]     // @binding(1) read_write
 * params: EvalParams             // @binding(2) uniform  (12 x u32 = 48 bytes)
 * param_vals[param]              // @binding(3) read     (only with params)
 * ```
 *
 * `BodeGpu` keeps every `GPUBuffer` alive across frames. A parameter sweep only
 * rewrites the tiny `param_vals` storage buffer (a handful of floats) and
 * re-dispatches; the computed response stays resident in `outputBuffer`, so a
 * render pass can bind it directly as a vertex/instance buffer — **no CPU
 * readback per frame**.
 *
 * The shader evaluates the *real-valued* programme it was compiled from. A
 * Bode magnitude plot therefore compiles the magnitude expression over ω:
 *
 * ```js
 * // |H(jω)| = gm R1 R2 / sqrt((R1 + R2)^2 + (ω C R1 R2)^2)
 * const mag = zym.parse("gm*R_1*R_2 / sqrt((R_1 + R_2)^2 + (w*C*R_1*R_2)^2)");
 * const prog = zym.compile([mag], [w], [R1, R2, C, gm]);
 *
 * const w = new Float32Array(nPts);          // log-spaced frequencies
 * for (let p = 0; p < nPts; p++) w[p] = 2 * Math.PI * 10 ** (p / nPts * 6);
 *
 * const gpu = await BodeGpu.create({ prog, nPts, inputs: [w] });
 * await gpu.run([1e3, 1e3, 1e-9, 2e-3]);     // params only
 * await gpu.run([1e4, 1e3, 1e-9, 2e-3]);     // next frame
 * // draw: a pipeline whose vertex buffer is gpu.outputBuffer (VERTEX usage)
 * ```
 *
 * Complex responses: the emitted shader is real-valued, so compile one
 * programme per real channel you want on the GPU (magnitude, phase, or the
 * real/imaginary parts after symbolic expansion) and create one `BodeGpu` per
 * programme; they can share the same frequency plane.
 */

/** `EvalParams` in the emitted WGSL: 12 u32 words (three header words, one pad,
 *  and the eight-word `FpCtx` placeholder kept for layout stability). */
const META_BYTES = 48;

/**
 * A persistent WebGPU compute pipeline plus buffers for one compiled
 * `zym-wasm` programme.
 */
export class BodeGpu {
  /** @type {GPUDevice} */ #device;
  /** @type {GPUComputePipeline} */ #pipeline;
  /** @type {GPUBindGroup} */ #bindGroup;
  /** @type {GPUBuffer} */ #inputBuffer;
  /** @type {GPUBuffer} */ #outputBuffer;
  /** @type {GPUBuffer} */ #paramsBuffer;
  /** @type {GPUBuffer} */ #metaBuffer;
  /** @type {Float32Array | Float64Array} */ #paramsStaging;
  /** @type {ArrayBuffer} */ #metaStaging;
  #nPts;
  #nVars;
  #nParams;
  #nOutputs;
  #workgroupSize;
  #bytesPerElement;
  #hasParams;
  #destroyed = false;

  /**
   * @param {object} options
   * @param {object} options.prog             Compiled `ZymCompiledProgram`.
   * @param {number} options.nPts             Number of points in the sweep.
   * @param {Array<Float32Array|Float64Array|number[]>} [options.inputs]
   *        One plane per variable (`numVars` planes of `nPts` values).
   * @param {"f32"|"f64"} [options.precision="f32"]
   * @param {GPUDevice} [options.device]      Reuse an existing device.
   * @param {number} [options.workgroupSize]  Override the descriptor value.
   * @returns {Promise<BodeGpu>}
   */
  static async create({
    prog,
    nPts,
    inputs = [],
    precision = "f32",
    device,
    workgroupSize,
  } = {}) {
    if (!prog || typeof prog.wgslDescriptor !== "function") {
      throw new TypeError("BodeGpu.create needs a ZymCompiledProgram");
    }
    if (!Number.isInteger(nPts) || nPts <= 0) {
      throw new RangeError("nPts must be a positive integer");
    }
    if (!device) {
      if (typeof navigator === "undefined" || !navigator.gpu) {
        throw new Error(
          "WebGPU is not available (navigator.gpu is undefined); pass an explicit device in non-browser hosts"
        );
      }
      const adapter = await navigator.gpu.requestAdapter();
      if (!adapter) throw new Error("WebGPU adapter request failed");
      device = await adapter.requestDevice();
    }
    if (precision === "f64" && !device.features.has("shader-f64")) {
      throw new Error(
        'WGSL "f64" precision requires the "shader-f64" device feature'
      );
    }
    const desc = prog.wgslDescriptor(precision);
    const bytesPerElement = precision === "f64" ? 8 : 4;
    const hasParams = desc.hasParams;

    const metaBuffer = device.createBuffer({
      label: "zym meta",
      size: META_BYTES,
      usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
    });
    const paramsBuffer = device.createBuffer({
      label: "zym param_vals",
      // A zero-size storage binding is invalid; keep one element when unused.
      size: Math.max(1, desc.numParams) * bytesPerElement,
      usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST,
    });
    const inputBuffer = device.createBuffer({
      label: "zym inputs",
      size: Math.max(1, desc.numVars * nPts) * bytesPerElement,
      usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST,
    });
    const outputBuffer = device.createBuffer({
      label: "zym outputs",
      size: Math.max(1, desc.numOutputs * nPts) * bytesPerElement,
      usage:
        GPUBufferUsage.STORAGE |
        GPUBufferUsage.COPY_DST |
        GPUBufferUsage.COPY_SRC |
        GPUBufferUsage.VERTEX,
    });
    const module = device.createShaderModule({
      label: "zym straight-line evaluator",
      code: desc.shader,
    });
    const pipeline = device.createComputePipeline({
      label: "zym compute",
      layout: "auto",
      compute: { module, entryPoint: "main" },
    });
    const entries = [
      { binding: desc.bindings.inputs, resource: { buffer: inputBuffer } },
      { binding: desc.bindings.outputs, resource: { buffer: outputBuffer } },
      { binding: desc.bindings.meta, resource: { buffer: metaBuffer } },
    ];
    if (hasParams) {
      entries.push({
        binding: desc.bindings.params,
        resource: { buffer: paramsBuffer },
      });
    }
    const bindGroup = device.createBindGroup({
      label: "zym bindings",
      layout: pipeline.getBindGroupLayout(0),
      entries,
    });

    const self = new BodeGpu();
    self.#device = device;
    self.#pipeline = pipeline;
    self.#bindGroup = bindGroup;
    self.#inputBuffer = inputBuffer;
    self.#outputBuffer = outputBuffer;
    self.#paramsBuffer = paramsBuffer;
    self.#metaBuffer = metaBuffer;
    self.#nPts = nPts;
    self.#nVars = desc.numVars;
    self.#nParams = desc.numParams;
    self.#nOutputs = desc.numOutputs;
    self.#workgroupSize = workgroupSize ?? desc.workgroupSize;
    self.#bytesPerElement = bytesPerElement;
    self.#hasParams = hasParams;
    self.#metaStaging = new ArrayBuffer(META_BYTES);
    self.#paramsStaging =
      bytesPerElement === 8
        ? new Float64Array(desc.numParams)
        : new Float32Array(desc.numParams);
    self.#writeMeta();
    if (inputs.length !== 0) {
      self.writeInputs(inputs);
    }
    return self;
  }

  /** Point count of the sweep. */
  get numPoints() {
    return this.#nPts;
  }

  /** Number of fused outputs. */
  get numOutputs() {
    return this.#nOutputs;
  }

  /** Number of per-point variables. */
  get numVars() {
    return this.#nVars;
  }

  /** Number of per-sweep parameters. */
  get numParams() {
    return this.#nParams;
  }

  /**
   * The resident output `GPUBuffer` (`STORAGE | COPY_SRC | VERTEX`).
   *
   * Bind it directly in a render pass — no readback required.
   */
  get outputBuffer() {
    return this.#outputBuffer;
  }

  /** Typed array matching the shader precision. */
  get typedArray() {
    return this.#bytesPerElement === 8 ? Float64Array : Float32Array;
  }

  #writeMeta() {
    const u32 = new Uint32Array(this.#metaStaging);
    u32[0] = this.#nPts;
    u32[1] = this.#nVars;
    u32[2] = this.#nOutputs;
    this.#device.queue.writeBuffer(this.#metaBuffer, 0, this.#metaStaging);
  }

  /** Uploads one plane per variable (`numVars * nPts` values total). */
  writeInputs(planes) {
    if (this.#destroyed) throw new Error("BodeGpu is destroyed");
    if (planes.length !== this.#nVars) {
      throw new RangeError(
        `expected ${this.#nVars} input plane(s), got ${planes.length}`
      );
    }
    const T = this.typedArray;
    const flat = new T(this.#nVars * this.#nPts);
    planes.forEach((plane, v) => {
      if (plane.length !== this.#nPts) {
        throw new RangeError(
          `input plane ${v} has ${plane.length} value(s), expected ${this.#nPts}`
        );
      }
      flat.set(plane, v * this.#nPts);
    });
    this.#device.queue.writeBuffer(this.#inputBuffer, 0, flat);
  }

  /**
   * Recomputes the sweep with a new parameter vector.
   *
   * Only the tiny `param_vals` storage buffer is rewritten; input and output
   * buffers stay resident.
   *
   * @param {Float32Array|Float64Array|number[]} [params]
   * @returns {Promise<void>} resolves when the GPU finished the dispatch.
   */
  async run(params = []) {
    if (this.#destroyed) throw new Error("BodeGpu is destroyed");
    if (params.length !== this.#nParams) {
      throw new RangeError(
        `expected ${this.#nParams} param value(s), got ${params.length}`
      );
    }
    if (this.#hasParams) {
      this.#paramsStaging.set(params);
      this.#device.queue.writeBuffer(
        this.#paramsBuffer,
        0,
        this.#paramsStaging
      );
    }
    const encoder = this.#device.createCommandEncoder({ label: "zym sweep" });
    const pass = encoder.beginComputePass({ label: "zym sweep" });
    pass.setPipeline(this.#pipeline);
    pass.setBindGroup(0, this.#bindGroup);
    pass.dispatchWorkgroups(Math.ceil(this.#nPts / this.#workgroupSize));
    pass.end();
    this.#device.queue.submit([encoder.finish()]);
    await this.#device.queue.onSubmittedWorkDone();
  }

  /**
   * Copies the resident output buffer back to the CPU.
   *
   * This is the **exception**, not the frame path: it exists for tests and
   * one-off exports. Live rendering should consume {@link outputBuffer}
   * directly on the GPU.
   */
  async readOutputs() {
    if (this.#destroyed) throw new Error("BodeGpu is destroyed");
    const byteLen = this.#nOutputs * this.#nPts * this.#bytesPerElement;
    const staging = this.#device.createBuffer({
      label: "zym readback",
      size: byteLen,
      usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST,
    });
    const encoder = this.#device.createCommandEncoder({
      label: "zym readback",
    });
    encoder.copyBufferToBuffer(this.#outputBuffer, 0, staging, 0, byteLen);
    this.#device.queue.submit([encoder.finish()]);
    await staging.mapAsync(GPUMapMode.READ);
    const out = new this.typedArray(staging.getMappedRange().slice(0));
    staging.unmap();
    staging.destroy();
    return out;
  }

  /** Releases every GPU resource. */
  destroy() {
    if (this.#destroyed) return;
    this.#destroyed = true;
    this.#inputBuffer.destroy();
    this.#outputBuffer.destroy();
    this.#paramsBuffer.destroy();
    this.#metaBuffer.destroy();
  }
}

/**
 * Convenience factory mirroring the class API.
 * @returns {Promise<BodeGpu>}
 */
export function createBodeGpu(options) {
  return BodeGpu.create(options);
}
