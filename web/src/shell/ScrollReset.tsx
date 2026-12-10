import { useLayoutEffect } from "react";
import { useLocation, useNavigationType } from "react-router";

/**
 * Starts every newly opened page at its top. Back and forward (POP) are left to the
 * browser. Only a path change counts: filters in the query string keep the position.
 */
export function ScrollReset() {
  const { pathname } = useLocation();
  const type = useNavigationType();
  useLayoutEffect(() => {
    if (type !== "POP") window.scrollTo(0, 0);
    // `type` changes together with the path, so the path alone is the trigger.
  }, [pathname]);
  return null;
}
