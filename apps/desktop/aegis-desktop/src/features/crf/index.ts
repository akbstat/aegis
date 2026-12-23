export * from "./pages";
export * from "./data/list";

// The pieces the reference feature reuses. The reference form view is
// the project's form view without its editing, so it needs the item
// row, the annotation area, the annotation ordering and the
// not-submitted tag — and nothing else. Exporting the whole component
// and detail surface would put the editing dialogs and the annotation
// mutations in the reference feature's reach.
export { useCrfFormDetail } from "./data/detail";
export {
  CrfAnnotationArea,
  CrfItemRow,
  // The not-submitted tag carries no mutation of its own: with no
  // `onDelete` the chip renders with no delete affordance, which is
  // exactly what a read-only view wants.
  NotSubmittedChip,
  annotationColor,
  sortByDomainAnnotationOrder,
  sortItemDetailAnnotations,
} from "./components";
