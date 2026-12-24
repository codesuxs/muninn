import { QueryClient, QueryClientProvider, useQueryClient } from "@tanstack/react-query";
import { useTable } from "@tanstack/react-table";
import { useVirtualizer } from "@tanstack/react-virtual";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import { App } from "./App";

test("the local shell identifies the build and its limits", () => {
  const html = renderToStaticMarkup(<App />);
  expect(html).toContain("<h1>Muninn</h1>");
  expect(html).toContain("not available yet");
});

test("the pinned TanStack adapters render together under React", () => {
  const client = new QueryClient();
  client.setQueryData(["fixture"], [{ id: "row" }]);
  function Fixture() {
    const data = useQueryClient().getQueryData<{ id: string }[]>(["fixture"]) ?? [];
    const table = useTable({ data, columns: [{ accessorKey: "id" }], features: {} });
    const rows = useVirtualizer({
      count: table.options.data.length,
      getScrollElement: () => null,
      estimateSize: () => 32,
    });
    return <span>{rows.getTotalSize()}</span>;
  }
  expect(renderToStaticMarkup(
    <QueryClientProvider client={client}><Fixture /></QueryClientProvider>
  )).toBe("<span>32</span>");
});
