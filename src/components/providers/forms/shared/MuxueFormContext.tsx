import { createContext, useContext, type ReactNode } from "react";

export const MuxueFormContext = createContext(false);

export function useMuxueForm() {
  return useContext(MuxueFormContext);
}

export function ConnectionFields({ children }: { children: ReactNode }) {
  return useMuxueForm() ? null : children;
}
