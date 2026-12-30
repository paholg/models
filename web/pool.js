// Wasm modules on threads of their own, so that a project's objects are drawn
// side by side and the page never waits for one.

// Wasm memory never shrinks, so a worker that has grown past this is replaced.
const LARGEST = 600e6;

export class Cancelled extends Error {}
export class TooLong extends Error {}

export class Pool {
  // `build` has the URLs of a module and of the JavaScript that calls it.
  static async load(build, fonts) {
    const module = await WebAssembly.compileStreaming(fetch(build.wasm));
    const glue = await import(build.glue);
    await glue.default({ module_or_path: module });
    fonts.forEach((font) => glue.add_font(font));
    return new Pool({ glue: build.glue, module, fonts }, glue);
  }

  // `here` is a module on the page's own thread, for what takes no time:
  // listing projects, and what they make of their parameters.
  constructor(load, here) {
    this.load = load;
    this.here = here;
    this.queue = [];
    this.workers = new Set();
    this.size = Math.max(1, Math.min(8, (navigator.hardwareConcurrency || 4) - 1));
  }

  // `limit` is how many seconds the call may take, once it starts.
  run(call, args, limit) {
    return new Promise((resolve, reject) => {
      this.queue.push({ call, args, limit, resolve, reject });
      this.next();
    });
  }

  next() {
    if (!this.queue.length) return;
    const idle = [...this.workers].find((worker) => worker.ready && !worker.job);
    if (idle) {
      const job = this.queue.shift();
      idle.job = job;
      if (job.limit) {
        job.timer = setTimeout(() => {
          this.drop(idle);
          job.reject(new TooLong(`it took over ${job.limit} s`));
          this.next();
        }, 1000 * job.limit);
      }
      idle.postMessage({ call: idle.job.call, args: idle.job.args });
      this.next();
    } else {
      const starting = [...this.workers].filter((worker) => !worker.ready).length;
      if (this.workers.size < this.size && starting < this.queue.length) {
        this.spawn();
        this.next();
      }
    }
  }

  spawn() {
    const worker = new Worker(new URL('worker.js', import.meta.url), { type: 'module' });
    this.workers.add(worker);
    worker.onmessage = ({ data }) => {
      if (data.ready) {
        worker.ready = true;
        this.next();
        return;
      }
      const { job } = worker;
      worker.job = null;
      clearTimeout(job.timer);
      if (data.broken || data.memory > LARGEST) this.drop(worker);
      if (data.error !== undefined) job.reject(new Error(data.error));
      else job.resolve({ value: data.value, seconds: data.seconds });
      this.next();
    };
    worker.onerror = (event) => {
      this.drop(worker);
      const job = worker.job ?? this.queue.shift();
      job?.reject(new Error(event.message || 'a worker did not start'));
      this.next();
    };
    worker.postMessage({ load: this.load });
  }

  drop(worker) {
    worker.terminate();
    clearTimeout(worker.job?.timer);
    this.workers.delete(worker);
  }

  // Forgets everything asked for. A call can't be interrupted, so the workers
  // that are in one are stopped.
  cancel() {
    const jobs = this.queue.splice(0);
    for (const worker of [...this.workers]) {
      if (worker.job) {
        jobs.push(worker.job);
        this.drop(worker);
      }
    }
    jobs.forEach((job) => job.reject(new Cancelled('cancelled')));
  }

  close() {
    this.cancel();
    [...this.workers].forEach((worker) => this.drop(worker));
  }
}
