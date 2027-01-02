// A store that lives in memory: for the tests and for trying the website on this computer.
import type { Org, Person, Request, Store } from "./core.ts";

export function memoryStore(now: () => number): Store & { requests: Request[] } {
  const orgs = new Map<string, Org>(), people = new Map<string, Person>(), codes = new Map<string, { hash: string; until: number }>();
  const hits = new Map<string, { n: number; since: number }>(), requests: Request[] = [];
  const copy = <T>(v: T): T => structuredClone(v);
  return {
    requests,
    async hit(key, limit, seconds) {
      const h = hits.get(key);
      const next = !h || now() - h.since > seconds * 1000 ? { n: 1, since: now() } : { n: h.n + 1, since: h.since };
      hits.set(key, next);
      return next.n <= limit;
    },
    async forgive(key) { hits.delete(key); },
    async org(id) { return copy(orgs.get(id) ?? null); },
    async saveOrg(o) { orgs.set(o.id, copy(o)); },
    async person(id) { return copy(people.get(id) ?? null); },
    async savePerson(p) { people.set(p.id, copy(p)); },
    async setCode(person, hash, until) { codes.set(person, { hash, until }); },
    async takeCode(person, hash, at) {
      const c = codes.get(person);
      if (!c || c.hash !== hash || at > c.until) return false;
      codes.delete(person);
      return true;
    },
    async byToken(hash) { return copy(requests.find((r) => r.token === hash) ?? null); },
    async list(org) { return copy(requests.filter((r) => r.org === org)); },
    async insert(r) { requests.push(copy(r)); },
    async update(r, was) {
      const i = requests.findIndex((x) => x.id === r.id && x.step === was.step && x.status === was.status);
      if (i < 0) return false;
      requests[i] = copy(r);
      return true;
    },
  };
}
