import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Update } from "@tauri-apps/plugin-updater";
import { describe, expect, it, vi } from "vitest";
import { ReleaseEntry } from "./api";
import { ChangelogModal, formatIsoDate, isNewerVersion } from "./Changelog";
import { fakeBackend } from "./test/backend";
import { changelog } from "./test/fixtures";

describe("isNewerVersion", () => {
  it.each([
    ["1.10.0", "1.9.9", true],
    ["v2.0.0", "1.9.9", true],
    ["1.2.3", "1.2.3", false],
    ["1.2.2", "1.2.3", false],
    ["1.2.3-beta", "1.2.3", false],
    ["em breve", "1.2.3", false],
  ])("%s é mais nova que %s: %s", (candidate, reference, expected) => {
    expect(isNewerVersion(candidate, reference)).toBe(expected);
  });
});

it("formata a data e devolve o texto que não for data", () => {
  expect(formatIsoDate("2026-12-16")).toBe("16/12/2026");
  expect(formatIsoDate("logo")).toBe("logo");
});

describe("ChangelogModal", () => {
  const release = (version: string, changes: Partial<ReleaseEntry> = {}): ReleaseEntry => ({
    version,
    label: `v${version}`,
    date: "2026-12-16",
    unreleased: false,
    items: [{ lead: "Quadro", text: "agora com `arca list` e **filtros**" }],
    ...changes,
  });
  const props = { seenBeforeOpen: null, installedVersion: "1.2.3", availableUpdate: null, updateProgress: null, onInstallUpdate: () => {}, onClose: () => {} };

  it("marca a atual, as novas desde a última leitura e a que vem aí", () => {
    const releases = [release("", { label: "Próxima", unreleased: true, date: null }), release("1.2.3"), release("1.2.2"), release("1.2.1")];
    render(<ChangelogModal {...props} seenBeforeOpen="1.2.1" data={changelog({ releases })} />);
    const badge = (label: string) => screen.getByText(label, { selector: ".mono" }).parentElement!.querySelector(".changelog-badge")?.textContent;
    expect([badge("Próxima"), badge("v1.2.3"), badge("v1.2.2"), badge("v1.2.1")]).toEqual(["em breve", "atual", "novo", undefined]);
    expect(screen.getAllByText("arca list")[0].tagName).toBe("CODE");
    expect(screen.getAllByText("filtros")[0].tagName).toBe("STRONG");
  });

  it("mostra as notas da atualização disponível e instala", async () => {
    const onInstallUpdate = vi.fn();
    const update = { version: "1.3.0", body: "Resumo\n\n- item um\n- item dois" } as Update;
    render(<ChangelogModal {...props} data={changelog()} availableUpdate={update} onInstallUpdate={onInstallUpdate} />);
    expect(within(screen.getByRole("list")).getAllByRole("listitem").map((i) => i.textContent)).toEqual(["item um", "item dois"]);
    await userEvent.click(screen.getByRole("button", { name: "Atualizar e reiniciar" }));
    expect(onInstallUpdate).toHaveBeenCalled();
  });

  it("abre as versões no navegador", async () => {
    const backend = fakeBackend();
    render(<ChangelogModal {...props} data={null} />);
    expect(screen.getByText("Carregando novidades…")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: /Todas as versões/ }));
    expect(backend.calls("plugin:opener|open_url")).toHaveLength(1);
  });
});
