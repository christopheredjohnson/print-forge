import { useEffect, useState } from "react";
import { ApiError, checkJob, type CheckResponse } from "./api";
import { buildJob, defaultPrintReady } from "./model/template";
import type { Project } from "./model/types";

export type EngineStatus = "checking" | "ready" | "offline" | "error";

export interface EngineCheck {
  status: EngineStatus;
  response: CheckResponse | null;
  /** The project object the response describes; stale when it differs from the current one. */
  checked: Project | null;
  error?: string;
}

const DEBOUNCE_MS = 300;

/** Re-run the engine check (validation, layout and PDF preflight of every record) whenever the project changes. */
export function useEngineCheck(project: Project | null): EngineCheck {
  const [state, setState] = useState<EngineCheck>({ status: "checking", response: null, checked: null });

  useEffect(() => {
    if (!project) return;
    const controller = new AbortController();
    setState((previous) => ({ ...previous, status: "checking" }));
    const timer = setTimeout(async () => {
      try {
        // Check with the same print-ready setting Export starts with, so PDF
        // preflight problems show up while designing rather than at export.
        const response = await checkJob(buildJob(project, { printReady: defaultPrintReady(project) }), controller.signal);
        setState({ status: "ready", response, checked: project });
      } catch (error) {
        if ((error as Error).name === "AbortError") return;
        const offline = error instanceof ApiError && error.code === "network";
        setState({ status: offline ? "offline" : "error", response: null, checked: project, error: (error as Error).message });
      }
    }, DEBOUNCE_MS);
    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [project]);

  return state;
}
