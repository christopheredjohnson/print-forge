/** Client for the Studio app's JSON API (apps/studio-web). */
import type { UploadedImage } from "./model/image";
import type { Job } from "./model/template";
import type { Project } from "./model/types";

/** A `JobDiagnostic` from the Print Forge application crate. */
export interface Diagnostic {
  severity: "error" | "warning";
  phase: "validation" | "layout" | "preflight" | "rendering" | "output";
  code: string;
  message: string;
  path?: string;
  row_index?: number;
  page_index?: number;
  element_path?: string;
  innermost_element_path?: string;
}

/** Where a record failed layout: `code` is `text.overflow` or `layout.failed`,
 * `element_path` is the innermost failing element. */
export interface LayoutProblem {
  code: string;
  message: string;
  element_path: string;
  element_index?: number;
  item_index?: number;
}

export interface RowCheck {
  row_index: number;
  diagnostics: Diagnostic[];
  layout?: LayoutProblem;
}

export interface CheckResponse {
  ok: boolean;
  diagnostics: Diagnostic[];
  rows: RowCheck[];
}

export interface ProjectSummary {
  id: string;
  name: string;
  kind?: string;
  updated_at: number;
}

export interface StoredProject {
  id: string;
  updated_at: number;
  project: unknown;
}

export class ApiError extends Error {
  constructor(
    message: string,
    readonly status: number,
    readonly code: string,
    readonly check?: CheckResponse,
  ) {
    super(message);
  }
}

async function request(path: string, init: RequestInit = {}): Promise<Response> {
  let response: Response;
  try {
    response = await fetch(path, { ...init, headers: { "Content-Type": "application/json", ...init.headers } });
  } catch (error) {
    if ((error as Error).name === "AbortError") throw error;
    throw new ApiError("Can't reach the Studio server. Is it running?", 0, "network");
  }
  if (!response.ok) {
    let body: { error?: { code: string; message: string }; check?: CheckResponse } = {};
    try {
      body = await response.json();
    } catch {
      /* non-JSON error body */
    }
    throw new ApiError(body.error?.message ?? `Server error ${response.status}`, response.status, body.error?.code ?? "http", body.check);
  }
  return response;
}

export async function checkJob(job: Job, signal?: AbortSignal): Promise<CheckResponse> {
  return (await request("/api/check", { method: "POST", body: JSON.stringify(job), signal })).json();
}

export async function renderJob(job: Job): Promise<Blob> {
  return (await request("/api/render", { method: "POST", body: JSON.stringify(job) })).blob();
}

export async function listProjects(): Promise<ProjectSummary[]> {
  return (await request("/api/projects")).json();
}

export async function loadProject(id: string): Promise<StoredProject> {
  return (await request(`/api/projects/${encodeURIComponent(id)}`)).json();
}

export async function saveProject(project: Project): Promise<StoredProject> {
  return (await request(`/api/projects/${encodeURIComponent(project.id)}`, { method: "PUT", body: JSON.stringify({ project }) })).json();
}

/** Upload a logo or photo to a saved project. The server identifies the file
 * from its bytes, so the browser's type is only a hint. */
export async function uploadImage(projectId: string, file: Blob): Promise<UploadedImage> {
  const init = { method: "POST", body: file, headers: { "Content-Type": file.type || "application/octet-stream" } };
  return (await request(`/api/projects/${encodeURIComponent(projectId)}/uploads`, init)).json();
}

export async function deleteProject(id: string): Promise<void> {
  await request(`/api/projects/${encodeURIComponent(id)}`, { method: "DELETE" });
}
