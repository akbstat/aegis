import { FormControl, InputLabel, MenuItem, Select } from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import type { ProjectSdtmVersionView } from "../../../shared/api";

interface Props {
  versions: ProjectSdtmVersionView[];
  value: number | null;
  onChange: (versionId: number) => void;
  disabled?: boolean;
}

/**
 * Select dropdown of a project's SDTM versions. Disabled when there are
 * no versions yet; the placeholder shows when the value is null.
 */
export function ProjectSdtmVersionDropdown({
  versions,
  value,
  onChange,
  disabled,
}: Props) {
  const { t } = useI18n();
  return (
    <FormControl size="small" sx={{ minWidth: 200 }} disabled={disabled}>
      <InputLabel id="project-sdtm-version-select-label">
        {t("projectSdtm.version.label")}
      </InputLabel>
      <Select<number | "">
        labelId="project-sdtm-version-select-label"
        label={t("projectSdtm.version.label")}
        value={value ?? ""}
        onChange={(e) => {
          const v = Number(e.target.value);
          if (Number.isFinite(v) && v > 0) onChange(v);
        }}
      >
        {versions.map((v) => (
          <MenuItem key={v.id} value={v.id}>
            {v.versionName}
          </MenuItem>
        ))}
      </Select>
    </FormControl>
  );
}
