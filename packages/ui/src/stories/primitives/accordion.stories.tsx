
import { Accordion, AccordionItem, AccordionPanel, AccordionTrigger } from "../../primitives/accordion";

export default { title: "Primitives/Accordion", tags: ["autodocs"] };

export const Checks = {
  render: () => (
    <Accordion defaultValue={["flambement"]}>
      <AccordionItem value="flambement">
        <AccordionTrigger>Flambement (§6.3.1)</AccordionTrigger>
        <AccordionPanel>
          λ̄_y = 0,74 → χ = 0,80 · N_b,Rd = 1 148 kN.
        </AccordionPanel>
      </AccordionItem>
      <AccordionItem value="deversement">
        <AccordionTrigger>Déversement (§6.3.2)</AccordionTrigger>
        <AccordionPanel>
          λ̄_LT = 0,52 · Cmi = 1,0 (Annexe A) · M_cr = 84 kN·m.
        </AccordionPanel>
      </AccordionItem>
    </Accordion>
  ),
};
