import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, screen, waitFor } from "@testing-library/react";
import { userEvent } from "@testing-library/user-event";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import {
  useCreateProjectSdtmDomain,
  useCreateProjectSdtmVersion,
  useDeleteProjectSdtmDomain,
  useListProjectSdtmDomains,
  useListProjectSdtmVersions,
} from "../../../features/project-sdtm";
import { queryKeys } from "../../../shared/query";
import type {
  CreateProjectSdtmDomainInput,
  ProjectSdtmDomainView,
  ProjectSdtmVersionView,
} from "../../../shared/api";
import { mockCommands } from "../../helpers/tauri-mock";
import { renderWithQueryClient } from "../../helpers/render-with-query-client";

const version: ProjectSdtmVersionView = {
  id: 7,
  projectCode: "alpha",
  versionName: "2026-03-27",
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

const domain: ProjectSdtmDomainView = {
  id: 11,
  sdtmProjectVersionId: 7,
  domainCode: "AE",
  category: "Events",
  descriptions: [],
  keyVariables: [],
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

beforeEach(() => {
  (invoke as unknown as ReturnType<typeof vi.fn>).mockReset();
  cleanup();
});

function VersionsProbe({ projectCode }: { projectCode: string | null }) {
  const q = useListProjectSdtmVersions(projectCode);
  return <span data-testid="count">{q.data?.length ?? "none"}</span>;
}

function DomainsProbe({ versionId }: { versionId: number | null }) {
  const q = useListProjectSdtmDomains(versionId);
  return <span data-testid="count">{q.data?.length ?? "none"}</span>;
}

function CreateVersionHarness({ projectCode }: { projectCode: string }) {
  const m = useCreateProjectSdtmVersion(projectCode);
  return (
    <button onClick={() => m.mutate({ versionName: "2026-03-27" })}>
      create version
    </button>
  );
}

function CreateDomainHarness() {
  const m = useCreateProjectSdtmDomain();
  return (
    <button
      onClick={() => {
        const input: CreateProjectSdtmDomainInput = {
          sdtmProjectVersionId: 7,
          domainCode: "AE",
          category: "Events",
          descriptions: [],
          keyVariables: [],
        };
        m.mutate(input);
      }}
    >
      create domain
    </button>
  );
}

function DeleteDomainHarness() {
  const m = useDeleteProjectSdtmDomain();
  return (
    <button onClick={() => m.mutate({ id: 11, versionId: 7 })}>
      delete domain
    </button>
  );
}

describe("useListProjectSdtmVersions", () => {
  it("does not fetch when projectCode is null", async () => {
    mockCommands({ list_project_sdtm_versions: () => ({ versions: [] }) });
    renderWithQueryClient(<VersionsProbe projectCode={null} />);
    await new Promise((r) => setTimeout(r, 0));
    expect(invoke).not.toHaveBeenCalled();
  });

  it("invokes the list command with the project code and exposes the versions", async () => {
    mockCommands({
      list_project_sdtm_versions: () => ({ versions: [version] }),
    });
    renderWithQueryClient(<VersionsProbe projectCode="alpha" />);
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("list_project_sdtm_versions", {
        projectCode: "alpha",
      });
      expect(screen.getByTestId("count").textContent).toBe("1");
    });
  });
});

describe("useListProjectSdtmDomains", () => {
  it("does not fetch when versionId is null", async () => {
    mockCommands({
      list_project_sdtm_domains_by_version: () => ({ domains: [] }),
    });
    renderWithQueryClient(<DomainsProbe versionId={null} />);
    await new Promise((r) => setTimeout(r, 0));
    expect(invoke).not.toHaveBeenCalled();
  });

  it("invokes the list command with the version id and exposes the domains", async () => {
    mockCommands({
      list_project_sdtm_domains_by_version: () => ({ domains: [domain] }),
    });
    renderWithQueryClient(<DomainsProbe versionId={7} />);
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith(
        "list_project_sdtm_domains_by_version",
        { versionId: 7 },
      );
      expect(screen.getByTestId("count").textContent).toBe("1");
    });
  });
});

describe("useCreateProjectSdtmVersion", () => {
  it("invokes the create command and invalidates the project's version list", async () => {
    mockCommands({ create_project_sdtm_version: () => version });
    const { client } = renderWithQueryClient(
      <CreateVersionHarness projectCode="alpha" />,
    );
    const spy = vi.spyOn(client, "invalidateQueries");
    await userEvent.click(screen.getByRole("button", { name: "create version" }));
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("create_project_sdtm_version", {
        projectCode: "alpha",
        versionName: "2026-03-27",
      });
      expect(spy).toHaveBeenCalledWith(
        expect.objectContaining({
          queryKey: queryKeys.projectSdtm.versionsByProject("alpha"),
        }),
      );
    });
  });
});

describe("useCreateProjectSdtmDomain", () => {
  it("invokes the create command and invalidates the version's domain list", async () => {
    mockCommands({ create_project_sdtm_domain: () => domain });
    const { client } = renderWithQueryClient(<CreateDomainHarness />);
    const spy = vi.spyOn(client, "invalidateQueries");
    await userEvent.click(
      screen.getByRole("button", { name: "create domain" }),
    );
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("create_project_sdtm_domain", {
        input: {
          sdtmProjectVersionId: 7,
          domainCode: "AE",
          category: "Events",
          descriptions: [],
          keyVariables: [],
        },
      });
      expect(spy).toHaveBeenCalledWith(
        expect.objectContaining({
          queryKey: queryKeys.projectSdtm.domainsByVersion(7),
        }),
      );
    });
  });
});

describe("useDeleteProjectSdtmDomain", () => {
  it("invokes the delete command and invalidates the version's domain list", async () => {
    mockCommands({ delete_project_sdtm_domain: () => undefined });
    const { client } = renderWithQueryClient(<DeleteDomainHarness />);
    const spy = vi.spyOn(client, "invalidateQueries");
    await userEvent.click(
      screen.getByRole("button", { name: "delete domain" }),
    );
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("delete_project_sdtm_domain", {
        id: 11,
      });
      expect(spy).toHaveBeenCalledWith(
        expect.objectContaining({
          queryKey: queryKeys.projectSdtm.domainsByVersion(7),
        }),
      );
    });
  });
});
