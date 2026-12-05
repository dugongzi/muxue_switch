import { createRoot } from "react-dom/client";
import { ThemeProvider } from "@/components/theme-provider";
import { MuxueRecharge } from "@/components/MuxueRecharge";
import i18n, { i18nReady } from "./i18n";
import { initializeInputModality } from "@/lib/inputModality";
import "./index.css";

void i18nReady.then(() => {
  initializeInputModality();
  document.title = i18n.t("recharge.title");
  createRoot(document.getElementById("root")!).render(
    <ThemeProvider>
      <MuxueRecharge />
    </ThemeProvider>,
  );
});
