
import { Tab, TabIndicator, TabPanel, TabsList, TabsRoot } from "../../primitives/Tabs";

export default { title: "Primitives/Tabs", tags: ["autodocs"] };

export const StudioSteps = {
  render: () => (
    <TabsRoot defaultValue="geometry">
      <TabsList>
        <Tab value="geometry">Géométrie</Tab>
        <Tab value="loads">Charges</Tab>
        <Tab value="results">Résultats</Tab>
        <TabIndicator />
      </TabsList>
      <TabPanel value="geometry">Nœuds, barres et sections.</TabPanel>
      <TabPanel value="loads">Cas de charges EN 1990 et combinaisons.</TabPanel>
      <TabPanel value="results">Vérifications EC3 / EC5 / EC8.</TabPanel>
    </TabsRoot>
  ),
};
