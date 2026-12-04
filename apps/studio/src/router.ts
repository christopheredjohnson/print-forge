import { useEffect, useState } from "react";

/** Hash routes: `#/` lists projects; `#/p/<id>` edits one. */
export function useRoute(): string {
  const [hash, setHash] = useState(() => window.location.hash);
  useEffect(() => {
    const onChange = () => setHash(window.location.hash);
    window.addEventListener("hashchange", onChange);
    return () => window.removeEventListener("hashchange", onChange);
  }, []);
  return hash.replace(/^#/, "") || "/";
}

export function navigate(path: string) {
  window.location.hash = path;
}
