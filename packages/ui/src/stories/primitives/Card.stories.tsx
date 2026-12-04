
import { Card, CardBody, CardTitle } from "../../primitives/Card";

export default { title: "Primitives/Card", component: Card, tags: ["autodocs"] };

export const Default = {
  render: () => (
    <Card className="w-[300px]">
      <CardTitle>IPE 200 — flexion</CardTitle>
      <CardBody className="text-[13px] text-ink-secondary">
        M_Rd = 53,8 kN·m · V_Rd = 88,2 kN — EN 1993-1-1 §6.2.5.
      </CardBody>
    </Card>
  ),
};
