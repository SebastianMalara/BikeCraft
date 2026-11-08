export class CoreUnavailableError extends Error {}

export class CoreClient {
  #worker;
  #pending;
  #nextId = 0;
  #onIdleFailure;

  constructor(onIdleFailure) {
    this.#onIdleFailure = onIdleFailure;
  }

  start(revision, resources) {
    this.#worker?.terminate();
    this.discardPending();
    let worker;
    try {
      worker = new Worker("/core-worker.js", {type: "module"});
    } catch {
      this.#worker = undefined;
      return Promise.reject(new CoreUnavailableError("Avvio del processo di calcolo non riuscito."));
    }
    this.#worker = worker;
    worker.addEventListener("message", ({data}) => {
      const pending = this.#pending;
      if (this.#worker !== worker || !pending || data?.id !== pending.id || data.revision !== pending.revision) return;
      if (data.type === "unavailable") {
        this.#fail(data.message);
      } else if (data.type === "success") {
        this.#settle("resolve", data.result);
      } else if (data.type === "input-error") {
        this.#settle("reject", Object.assign(new Error(data.message), {details: data.details}));
      }
    });
    worker.addEventListener("error", (event) => {
      event.preventDefault();
      if (this.#worker === worker) this.#fail("Il processo di calcolo si è interrotto.");
    });
    worker.addEventListener("messageerror", () => {
      if (this.#worker === worker) this.#fail("La risposta del processo di calcolo è illeggibile.");
    });
    return this.#send("init", revision, resources, 15_000);
  }

  request(revision, request) {
    const operation = request.operation;
    const extended = ["studio.pdf", "studio.raster", "studio.dxf", "studio.batch", "studio.construction", "studio.morph", "studio.steering_animation", "studio.rider_animation"];
    const timeout = operation === "studio.gif" ? 60_000 : extended.includes(operation) ? 30_000 : 5_000;
    return this.#send("request", revision, request, timeout);
  }

  discardPending() {
    this.#settle("reject", new Error("Richiesta superata."));
  }

  #settle(method, value) {
    const pending = this.#pending;
    if (!pending) return;
    this.#pending = undefined;
    clearTimeout(pending.timer);
    pending[method](value);
  }

  #fail(message) {
    this.#worker.terminate();
    this.#worker = undefined;
    const error = new CoreUnavailableError(message);
    if (this.#pending) this.#settle("reject", error);
    else this.#onIdleFailure(error);
  }

  #send(type, revision, payload, timeout) {
    if (!this.#worker) {
      return Promise.reject(new CoreUnavailableError("Il processo di calcolo si è interrotto."));
    }
    this.discardPending();
    const id = ++this.#nextId;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => this.#fail("Il processo di calcolo non risponde."), timeout);
      this.#pending = {id, revision, resolve, reject, timer};
      try {
        this.#worker.postMessage({type, id, revision, payload});
      } catch {
        this.#fail("Invio al processo di calcolo non riuscito.");
      }
    });
  }
}
