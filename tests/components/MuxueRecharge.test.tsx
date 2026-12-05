import { render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { MuxueRecharge } from "@/components/MuxueRecharge";

it("navigates to both destinations in the current WebView", () => {
  render(<MuxueRecharge />);
  const links = screen.getAllByRole("link");
  expect(links.map((link) => link.getAttribute("href"))).toEqual([
    "https://v2.muxueai.pro/purchase",
    "https://www.yuque.com/ababa-haoqq/ykpku4/tgnr1zsnpleavhoz?singleDoc",
  ]);
  for (const link of links) expect(link).not.toHaveAttribute("target");
});
