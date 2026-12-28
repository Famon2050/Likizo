import { Button } from "../components/ui/Button";
import { Input } from "../components/ui/Input";
import { Card } from "../components/ui/Card";
import { StatusPill } from "../components/ui/StatusPill";
import { PageHeader } from "../components/ui/PageHeader";
import { Tabs } from "../components/ui/Tabs";
import { TrendChart } from "../components/ui/TrendChart";

export function Gallery() {
  return (
    <div className="max-w-4xl space-y-12 pb-12">
      <PageHeader title="Component Gallery" subtitle="All states: default, hover, focus, disabled, error." />

      <section className="space-y-4">
        <h2 className="text-h2 font-semibold border-b border-ink-200 pb-2">Buttons</h2>
        <div className="flex flex-wrap gap-4 items-center">
          <Button>Primary</Button>
          <Button variant="secondary">Secondary</Button>
          <Button variant="danger">Danger</Button>
          <Button variant="ghost">Ghost</Button>
          <Button disabled>Disabled</Button>
          <Button isLoading>Loading</Button>
          <Button size="sm">Small</Button>
        </div>
      </section>

      <section className="space-y-4">
        <h2 className="text-h2 font-semibold border-b border-ink-200 pb-2">Inputs & Forms</h2>
        <div className="grid grid-cols-2 gap-6">
          <Input label="Default Input" placeholder="Enter text..." />
          <Input label="With Helper" placeholder="Enter text..." helperText="This is a hint." />
          <Input label="With Error" placeholder="Enter text..." error="This field is required." />
          <Input label="Disabled" placeholder="Cannot edit" disabled />
        </div>
      </section>

      <section className="space-y-4">
        <h2 className="text-h2 font-semibold border-b border-ink-200 pb-2">Status Pills</h2>
        <div className="flex flex-wrap gap-3">
          <StatusPill status="success">Approved</StatusPill>
          <StatusPill status="warning">Pending Decision</StatusPill>
          <StatusPill status="danger">Rejected</StatusPill>
          <StatusPill status="info">Registered</StatusPill>
          <StatusPill status="primary">Active</StatusPill>
          <StatusPill status="neutral">Draft</StatusPill>
          <StatusPill status="solid-danger">Overdue</StatusPill>
        </div>
      </section>

      <section className="space-y-4">
        <h2 className="text-h2 font-semibold border-b border-ink-200 pb-2">Cards</h2>
        <Card className="max-w-sm">
          <p className="text-label text-ink-500 mb-1">Total Employees</p>
          <p className="text-h1 font-bold text-ink-900 tnum">1,248</p>
          <p className="text-body-sm text-success-500 mt-2">+12 this month</p>
        </Card>
      </section>

      <section className="space-y-4">
        <h2 className="text-h2 font-semibold border-b border-ink-200 pb-2">Tabs and chart</h2>
        <Tabs tabs={[
          { id: "trend", label: "Trend", content: <TrendChart name="Days of leave" data={[{ label: "Jan", value: 4 }, { label: "Feb", value: 9 }, { label: "Mar", value: 6 }]} /> },
          { id: "about", label: "About", content: <p className="text-body text-ink-700">Sample data for checking the themes.</p> },
        ]} />
      </section>
    </div>
  );
}
