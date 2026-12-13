import { Island } from "./island/Island";
import { useBackendSync } from "./state/useBackendSync";

export function App() {
  useBackendSync();
  return <Island />;
}
