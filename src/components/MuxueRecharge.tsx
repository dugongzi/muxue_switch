import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";

export function MuxueRecharge() {
  const { t } = useTranslation();
  return (
    <main className="flex flex-col gap-3 p-6">
      <h1 className="text-lg font-semibold">{t("recharge.title")}</h1>
      <Button asChild>
        <a href="https://v2.muxueai.pro/purchase" rel="noreferrer">
          {t("recharge.internal")}
        </a>
      </Button>
      <Button asChild variant="outline">
        <a
          href="https://www.yuque.com/ababa-haoqq/ykpku4/tgnr1zsnpleavhoz?singleDoc"
          rel="noreferrer"
        >
          {t("recharge.backup")}
        </a>
      </Button>
    </main>
  );
}
