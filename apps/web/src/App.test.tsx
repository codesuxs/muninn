import { QueryClient, QueryClientProvider, useQueryClient } from "@tanstack/react-query";
import { useTable } from "@tanstack/react-table";
import { useVirtualizer } from "@tanstack/react-virtual";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import { App } from "./App";

test("the local workspace starts signed out", () => {
  const html = renderToStaticMarkup(<App />);
  expect(html).toContain("<h1>Muninn</h1>");
  expect(html).toContain("Sign in");
  expect(html).toContain("Enroll");
  expect(html).not.toContain("New event");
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
  expect(
    renderToStaticMarkup(
      <QueryClientProvider client={client}>
        <Fixture />
      </QueryClientProvider>,
    ),
  ).toBe("<span>32</span>");
});

import { uuid7 } from "./common";
test("revision identifiers use UUIDv7 with the RFC variant and a fresh random part", () => {
  const id = uuid7();
  expect(id).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
  expect(uuid7()).not.toBe(id);
});
