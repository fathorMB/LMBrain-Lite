import { createContext } from "react";

/** The asset classes with no mesh (#103): they have no triangle budget. */
export const NoMeshClasses = createContext<ReadonlySet<string>>(new Set());
