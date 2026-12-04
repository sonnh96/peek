import { useSyncExternalStore } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, FlowSummary } from "./api";

const MAX = 20_000;

/** Flow list kept outside React; components subscribe to a version counter. */
class FlowStore {
  map = new Map<number, FlowSummary>();
  order: number[] = [];
  version = 0;
  private listeners = new Set<() => void>();

  upsert(list: FlowSummary[]) {
    for (const s of list) {
      if (!this.map.has(s.id)) this.order.push(s.id);
      this.map.set(s.id, s);
    }
    if (this.order.length > MAX) {
      for (const id of this.order.splice(0, this.order.length - MAX)) this.map.delete(id);
    }
    this.bump();
  }
  clear() {
    this.map.clear();
    this.order = [];
    this.bump();
  }
  all(): FlowSummary[] {
    return this.order.map((id) => this.map.get(id)!);
  }
  private bump() {
    this.version++;
    this.listeners.forEach((l) => l());
  }
  subscribe = (l: () => void) => {
    this.listeners.add(l);
    return () => this.listeners.delete(l);
  };
  snapshot = () => this.version;
}

export const flows = new FlowStore();

let started = false;
export async function startFlowSync() {
  if (started) return;
  started = true;
  await listen<FlowSummary[]>("flows:update", (e) => flows.upsert(e.payload));
  await listen("flows:cleared", () => flows.clear());
  flows.upsert(await api.listFlows());
}

export function useFlowsVersion() {
  return useSyncExternalStore(flows.subscribe, flows.snapshot);
}
