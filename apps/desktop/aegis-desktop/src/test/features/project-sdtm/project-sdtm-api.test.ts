import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { api } from "../../../shared/api";
import { mockCommands, mockInvoke } from "../../helpers/tauri-mock";

/**
 * The invoke payload keys each command expects.
 *
 * Tauri v2 derives them from the Rust commands' Rust parameter names:
 * `tauri-macros` lower-camel-cases each parameter, and `tauri`'s
 * resolver looks that key up in the payload with no whole-payload
 * fallback. The Rust side keeps its own copy of this list, checked
 * against the command signatures by
 * `commands::project_sdtm::…::tests::invoke_keys_match_the_documented_shape`.
 */
const EXPECTED_INVOKE_KEYS: Record<string, string[]> = {
  list_project_sdtm_versions: ["projectCode"],
  create_project_sdtm_version: ["projectCode", "versionName"],
  list_project_sdtm_domains_by_version: ["versionId"],
  create_project_sdtm_domain: ["input"],
  delete_project_sdtm_domain: ["id"],
};

const DOMAIN_INPUT = {
  sdtmProjectVersionId: 7,
  domainCode: "AE",
  category: "Events" as const,
  descriptions: [
    {
      lang: "en",
      details: { description: "Adverse Events", structure: "One per subject" },
    },
  ],
  keyVariables: [],
};

describe("project sdtm api", () => {
  it("sends exactly the invoke keys the Rust commands expect", async () => {
    const cases: Array<[string, () => Promise<unknown>]> = [
      ["list_project_sdtm_versions", () => api.listProjectSdtmVersions("P1")],
      [
        "create_project_sdtm_version",
        () => api.createProjectSdtmVersion("P1", "2026-03-27"),
      ],
      [
        "list_project_sdtm_domains_by_version",
        () => api.listProjectSdtmDomainsByVersion(7),
      ],
      ["create_project_sdtm_domain", () => api.createProjectSdtmDomain(DOMAIN_INPUT)],
      ["delete_project_sdtm_domain", () => api.deleteProjectSdtmDomain(11)],
    ];

    mockCommands({
      list_project_sdtm_versions: () => ({ versions: [] }),
      create_project_sdtm_version: () => ({}),
      list_project_sdtm_domains_by_version: () => ({ domains: [] }),
      create_project_sdtm_domain: () => ({}),
      delete_project_sdtm_domain: () => undefined,
    });

    for (const [command, call] of cases) {
      mockInvoke.mockClear();
      await call();
      const payload = mockInvoke.mock.calls[0][1] as Record<string, unknown>;
      expect(Object.keys(payload).sort(), command).toEqual(
        [...EXPECTED_INVOKE_KEYS[command]].sort(),
      );
    }
  });

  it("invokes list_project_sdtm_versions with the project code", async () => {
    mockCommands({ list_project_sdtm_versions: () => ({ versions: [] }) });
    await api.listProjectSdtmVersions("P1");
    expect(mockInvoke).toHaveBeenCalledWith("list_project_sdtm_versions", {
      projectCode: "P1",
    });
  });

  it("unwraps the versions envelope", async () => {
    mockCommands({
      list_project_sdtm_versions: () => ({
        versions: [
          {
            id: 3,
            projectCode: "P1",
            versionName: "2026-03-27",
            createdAt: "2026-01-01T00:00:00Z",
            updatedAt: "2026-01-01T00:00:00Z",
          },
        ],
      }),
    });

    const versions = await api.listProjectSdtmVersions("P1");

    expect(versions).toHaveLength(1);
    expect(versions[0].versionName).toBe("2026-03-27");
  });

  it("invokes create_project_sdtm_version with the code and the name", async () => {
    mockCommands({ create_project_sdtm_version: () => ({}) });
    await api.createProjectSdtmVersion("P1", "2026-03-27");
    expect(mockInvoke).toHaveBeenCalledWith("create_project_sdtm_version", {
      projectCode: "P1",
      versionName: "2026-03-27",
    });
  });

  it("invokes list_project_sdtm_domains_by_version with the version id", async () => {
    mockCommands({
      list_project_sdtm_domains_by_version: () => ({ domains: [] }),
    });
    await api.listProjectSdtmDomainsByVersion(7);
    expect(mockInvoke).toHaveBeenCalledWith(
      "list_project_sdtm_domains_by_version",
      { versionId: 7 },
    );
  });

  it("unwraps the domains envelope", async () => {
    mockCommands({
      list_project_sdtm_domains_by_version: () => ({
        domains: [
          {
            id: 11,
            sdtmProjectVersionId: 7,
            domainCode: "AE",
            category: "Events",
            descriptions: [],
            keyVariables: [],
            createdAt: "2026-01-01T00:00:00Z",
            updatedAt: "2026-01-01T00:00:00Z",
          },
        ],
      }),
    });

    const domains = await api.listProjectSdtmDomainsByVersion(7);

    expect(domains).toHaveLength(1);
    expect(domains[0].domainCode).toBe("AE");
  });

  it("nests the create payload under the input key", async () => {
    mockCommands({ create_project_sdtm_domain: () => ({}) });
    await api.createProjectSdtmDomain(DOMAIN_INPUT);
    expect(mockInvoke).toHaveBeenCalledWith("create_project_sdtm_domain", {
      input: DOMAIN_INPUT,
    });
  });

  it("invokes delete_project_sdtm_domain with the id", async () => {
    mockCommands({ delete_project_sdtm_domain: () => undefined });
    await api.deleteProjectSdtmDomain(11);
    expect(mockInvoke).toHaveBeenCalledWith("delete_project_sdtm_domain", {
      id: 11,
    });
  });
});
