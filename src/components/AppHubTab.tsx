"use client";

import React, { useEffect, useMemo, useState } from "react";
import {
  ActionIcon,
  Affix,
  Alert,
  Avatar,
  Badge,
  Button,
  Card,
  Checkbox,
  Chip,
  Code,
  Divider,
  Drawer,
  Group,
  Paper,
  Progress,
  ScrollArea,
  SimpleGrid,
  Stack,
  Switch,
  Text,
  TextInput,
  Tooltip,
  Transition,
} from "@mantine/core";
import { DonutChart } from "@mantine/charts";
import { modals } from "@mantine/modals";
import { notifications } from "@mantine/notifications";
import {
  IconBolt,
  IconCheck,
  IconDownload,
  IconFolderOpen,
  IconInfoCircle,
  IconPackage,
  IconSearch,
  IconSparkles,
} from "@tabler/icons-react";
import {
  createBundleInstaller,
  downloadSelectedApps,
  formatBytes,
  getAppCatalog,
  isTauriRuntime,
  onDownloadProgress,
  openPathInExplorer,
  pickFolderDialog,
  searchWingetApps,
} from "@/lib/tauri";
import type { BundleCreationResult, CatalogApp, DownloadProgressEvent } from "@/types/app";

const PRESETS: Record<string, string[]> = {
  "Fresh PC Essentials": [
    "chrome",
    "7zip",
    "vlc",
    "everything",
    "powertoys",
    "bitwarden",
    "vcredist",
    "dotnet8",
  ],
  "Developer Workstation": [
    "vscode",
    "git",
    "nodejs",
    "python",
    "windowsterminal",
    "notepadpp",
    "docker",
    "postman",
  ],
  "Gaming Rig": ["steam", "discord", "vcredist", "vcredist86", "directx", "obs", "hwinfo"],
};

const CAT_COLORS = [
  "indigo.6",
  "cyan.6",
  "teal.6",
  "violet.6",
  "orange.6",
  "blue.6",
  "pink.6",
];

function getAppIconUrl(app: CatalogApp): string | undefined {
  if (app.downloadUrl) {
    try {
      const host = new URL(app.downloadUrl).hostname;
      return `https://www.google.com/s2/favicons?domain=${host}&sz=64`;
    } catch {
      return undefined;
    }
  }
  return undefined;
}

export default function AppHubTab() {
  const [catalog, setCatalog] = useState<CatalogApp[]>([]);
  const [wingetResults, setWingetResults] = useState<CatalogApp[]>([]);
  const [searchingWinget, setSearchingWinget] = useState(false);

  const [search, setSearch] = useState("");
  const [category, setCategory] = useState("All");
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());

  const [downloading, setDownloading] = useState(false);
  const [progressMap, setProgressMap] = useState<Record<string, DownloadProgressEvent>>({});

  // App Details Drawer
  const [detailApp, setDetailApp] = useState<CatalogApp | null>(null);

  // Bundle Creator Drawer
  const [bundleDrawerOpen, setBundleDrawerOpen] = useState(false);
  const [downloadOffline, setDownloadOffline] = useState(true);
  const [creatingBundle, setCreatingBundle] = useState(false);
  const [bundleResult, setBundleResult] = useState<BundleCreationResult | null>(null);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    getAppCatalog()
      .then(setCatalog)
      .catch((err) =>
        notifications.show({
          title: "Catalog Load Error",
          message: String(err),
          color: "red",
        })
      );

    let unlisten: (() => void) | undefined;
    onDownloadProgress((evt) => {
      setProgressMap((prev) => ({ ...prev, [evt.appId]: evt }));
    }).then((fn) => {
      unlisten = fn;
    });

    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const combinedApps = useMemo(() => {
    const map = new Map<string, CatalogApp>();
    catalog.forEach((a) => map.set(a.id, a));
    wingetResults.forEach((a) => {
      if (!map.has(a.id)) map.set(a.id, a);
    });
    return Array.from(map.values());
  }, [catalog, wingetResults]);

  const categories = useMemo(() => {
    const set = new Set<string>(["All", "Popular"]);
    combinedApps.forEach((a) => set.add(a.category));
    return Array.from(set);
  }, [combinedApps]);

  const filteredApps = useMemo(() => {
    const q = search.trim().toLowerCase();
    return combinedApps.filter((app) => {
      if (category === "Popular" && !app.popular) return false;
      if (category !== "All" && category !== "Popular" && app.category !== category) {
        return false;
      }
      if (!q) return true;
      return (
        app.name.toLowerCase().includes(q) ||
        app.description.toLowerCase().includes(q) ||
        app.wingetId.toLowerCase().includes(q) ||
        app.category.toLowerCase().includes(q)
      );
    });
  }, [combinedApps, category, search]);

  const selectedApps = useMemo(
    () => combinedApps.filter((a) => selectedIds.has(a.id)),
    [combinedApps, selectedIds]
  );

  const totalEstimatedMb = useMemo(
    () => selectedApps.reduce((acc, a) => acc + (a.estimatedSizeMb || 0), 0),
    [selectedApps]
  );

  const bundleCategoryChart = useMemo(() => {
    const counts: Record<string, number> = {};
    selectedApps.forEach((a) => {
      counts[a.category] = (counts[a.category] || 0) + Math.max(1, a.estimatedSizeMb || 10);
    });
    return Object.entries(counts).map(([cat, mb], idx) => ({
      name: cat,
      value: mb,
      color: CAT_COLORS[idx % CAT_COLORS.length],
    }));
  }, [selectedApps]);

  const toggleSelect = (id: string) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const applyPreset = (name: string) => {
    const ids = PRESETS[name] || [];
    setSelectedIds(new Set(ids));
    notifications.show({
      title: "Preset Applied",
      message: `Selected ${ids.length} programs from "${name}".`,
      color: "indigo",
    });
  };

  const handleWingetSearch = async () => {
    if (!search.trim()) return;
    setSearchingWinget(true);
    try {
      const res = await searchWingetApps(search);
      setWingetResults(res);
      if (res.length > 0) setCategory("All");
      notifications.show({
        title: "Winget Search",
        message: `Found ${res.length} packages matching "${search}".`,
        color: "teal",
      });
    } catch (err) {
      notifications.show({
        title: "Winget Search Error",
        message: String(err),
        color: "orange",
      });
    } finally {
      setSearchingWinget(false);
    }
  };

  const confirmFastDownload = () => {
    if (selectedApps.length === 0) return;
    modals.openConfirmModal({
      title: "Confirm Extra-Fast Multi-Connection Download",
      centered: true,
      children: (
        <Text size="sm">
          Download <strong>{selectedApps.length}</strong> selected installers (~
          <strong>{totalEstimatedMb} MB</strong>) using up to 8 parallel connections per
          file? You will choose the destination folder next.
        </Text>
      ),
      labels: { confirm: "Choose Folder & Download", cancel: "Cancel" },
      confirmProps: { color: "cyan" },
      onConfirm: async () => {
        try {
          const destDir = await pickFolderDialog("Choose Folder for Fast Downloads");
          if (!destDir) return;
          setDownloading(true);
          setProgressMap({});
          const summary = await downloadSelectedApps(selectedApps, destDir);
          notifications.show({
            title: "Downloads Complete",
            message: `Processed ${summary.length} installer downloads into ${destDir}`,
            color: "teal",
          });
        } catch (err) {
          notifications.show({
            title: "Download Failed",
            message: String(err),
            color: "red",
          });
        } finally {
          setDownloading(false);
        }
      },
    });
  };

  const handleCreateBundle = async () => {
    if (selectedApps.length === 0) return;
    try {
      const outDir = await pickFolderDialog("Choose Output Folder for Bundle Installer");
      if (!outDir) return;
      setCreatingBundle(true);
      setBundleResult(null);
      if (downloadOffline) setProgressMap({});
      const res = await createBundleInstaller(selectedApps, outDir, downloadOffline);
      setBundleResult(res);
      notifications.show({
        title: "Bundle Installer Created!",
        message: `Saved to ${res.outputDir}`,
        color: "teal",
      });
    } catch (err) {
      notifications.show({
        title: "Bundle Error",
        message: String(err),
        color: "red",
      });
    } finally {
      setCreatingBundle(false);
    }
  };

  return (
    <Stack gap="md">
      {/* Search, Winget Live Search & Presets */}
      <Paper withBorder p="md">
        <Stack gap="sm">
          <Group justify="space-between" wrap="wrap">
            <Group gap="xs" style={{ flex: 1, minWidth: 300 }}>
              <TextInput
                placeholder="Search catalog or query thousands of winget packages..."
                leftSection={<IconSearch size={16} />}
                value={search}
                onChange={(e) => setSearch(e.currentTarget.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") handleWingetSearch();
                }}
                style={{ flex: 1, maxWidth: 460 }}
              />
              <Button
                variant="light"
                color="indigo"
                loading={searchingWinget}
                onClick={handleWingetSearch}
              >
                Search Winget Online
              </Button>
            </Group>

            <Group gap="xs" wrap="wrap">
              <Text size="xs" c="dimmed" fw={600}>
                Quick Presets:
              </Text>
              {Object.keys(PRESETS).map((preset) => (
                <Button
                  key={preset}
                  size="xs"
                  variant="default"
                  leftSection={<IconSparkles size={13} />}
                  onClick={() => applyPreset(preset)}
                >
                  {preset}
                </Button>
              ))}
            </Group>
          </Group>

          <Chip.Group
            multiple={false}
            value={category}
            onChange={(val) => setCategory(val || "All")}
          >
            <Group gap={6}>
              {categories.map((cat) => (
                <Chip key={cat} value={cat} size="xs" variant="light">
                  {cat}
                </Chip>
              ))}
            </Group>
          </Chip.Group>
        </Stack>
      </Paper>

      {/* Floating Hover Action Card when 1+ catalog apps are selected */}
      <Affix position={{ bottom: 20, left: "50%" }} style={{ transform: "translateX(-50%)" }} zIndex={300}>
        <Transition mounted={selectedApps.length > 0} transition="slide-up" duration={180}>
          {(styles) => (
            <Paper
              style={{
                ...styles,
                borderColor: "var(--mantine-color-indigo-6)",
                boxShadow: "0 12px 32px rgba(0, 0, 0, 0.45)",
                minWidth: 520,
                maxWidth: "92vw",
              }}
              withBorder
              p="sm"
              radius="lg"
            >
              <Group justify="space-between" wrap="wrap" gap="sm">
                <Group gap="sm">
                  <Badge size="lg" color="indigo" variant="filled">
                    {selectedApps.length} Selected
                  </Badge>
                  <Text size="sm" fw={600} className="tabular-nums">
                    ~{totalEstimatedMb} MB · 8x Accelerated
                  </Text>
                </Group>
                <Group gap="xs">
                  <Button
                    size="xs"
                    variant="subtle"
                    color="gray"
                    onClick={() => setSelectedIds(new Set())}
                  >
                    Clear
                  </Button>
                  <Button
                    size="xs"
                    variant="light"
                    color="cyan"
                    leftSection={<IconBolt size={15} />}
                    loading={downloading}
                    onClick={confirmFastDownload}
                  >
                    Fast Download ({selectedApps.length})
                  </Button>
                  <Button
                    size="xs"
                    color="indigo"
                    leftSection={<IconPackage size={15} />}
                    onClick={() => {
                      setBundleResult(null);
                      setBundleDrawerOpen(true);
                    }}
                  >
                    Create Bundle Installer
                  </Button>
                </Group>
              </Group>
            </Paper>
          )}
        </Transition>
      </Affix>

      {/* Real-Time Multi-Connection Download Queue */}
      {Object.keys(progressMap).length > 0 && (
        <Paper withBorder p="md">
          <Group justify="space-between" mb="xs">
            <Text fw={700} size="sm">
              Multi-Connection Download Queue
            </Text>
            <Button size="xs" variant="subtle" onClick={() => setProgressMap({})}>
              Clear
            </Button>
          </Group>
          <Stack gap="xs">
            {Object.values(progressMap).map((evt) => {
              const pct =
                evt.totalBytes > 0
                  ? Math.min(100, Math.round((evt.downloadedBytes / evt.totalBytes) * 100))
                  : evt.status === "completed"
                  ? 100
                  : 0;
              return (
                <div key={evt.appId}>
                  <Group justify="space-between" mb={4}>
                    <Group gap={8}>
                      <Text size="xs" fw={600}>
                        {evt.appName}
                      </Text>
                      <Badge
                        size="xs"
                        color={
                          evt.status === "completed"
                            ? "teal"
                            : evt.status === "failed"
                            ? "red"
                            : "cyan"
                        }
                      >
                        {evt.status}
                      </Badge>
                    </Group>
                    <Text size="xs" c="dimmed" className="tabular-nums">
                      {formatBytes(evt.downloadedBytes)}
                      {evt.totalBytes > 0 ? ` / ${formatBytes(evt.totalBytes)}` : ""}
                      {evt.speedBytesPerSec > 0
                        ? ` · ${formatBytes(evt.speedBytesPerSec)}/s`
                        : ""}
                    </Text>
                  </Group>
                  <Progress
                    value={pct}
                    color={
                      evt.status === "completed"
                        ? "teal"
                        : evt.status === "failed"
                        ? "red"
                        : "cyan"
                    }
                    animated={evt.status === "downloading"}
                    size="sm"
                  />
                  {evt.error && (
                    <Text size="xs" c="red" mt={2}>
                      {evt.error}
                    </Text>
                  )}
                </div>
              );
            })}
          </Stack>
        </Paper>
      )}

      {/* App Cards Grid */}
      <SimpleGrid cols={{ base: 1, sm: 2, lg: 3 }} spacing="sm">
          {filteredApps.map((app) => {
            const isSelected = selectedIds.has(app.id);
            return (
              <Card
                key={app.id}
                withBorder
                padding="md"
                className="app-card-hover"
                bg={isSelected ? "var(--mantine-color-indigo-light)" : undefined}
                style={{
                  cursor: "pointer",
                  borderColor: isSelected ? "var(--mantine-color-indigo-5)" : undefined,
                }}
                onClick={() => toggleSelect(app.id)}
              >
                <Group justify="space-between" align="flex-start" wrap="nowrap">
                  <Group gap="sm" align="flex-start" wrap="nowrap" style={{ minWidth: 0 }}>
                    <Avatar
                      src={getAppIconUrl(app)}
                      size={36}
                      radius="md"
                      color="indigo"
                      mt={2}
                    >
                      {app.name.slice(0, 2).toUpperCase()}
                    </Avatar>
                    <div style={{ minWidth: 0 }}>
                      <Group gap={6} mb={4}>
                        <Text fw={700} size="sm" truncate>
                          {app.name}
                        </Text>
                        {app.popular && (
                          <Badge size="xs" color="yellow" variant="light">
                            Popular
                          </Badge>
                        )}
                      </Group>
                      <Text size="xs" c="dimmed" lineClamp={2} mb="xs">
                        {app.description}
                      </Text>
                      <Group gap={6}>
                        <Badge size="xs" variant="outline" color="gray">
                          {app.category}
                        </Badge>
                        {app.estimatedSizeMb > 0 && (
                          <Badge size="xs" variant="light" color="cyan">
                            ~{app.estimatedSizeMb} MB
                          </Badge>
                        )}
                        {app.downloadUrl && (
                          <Badge size="xs" variant="light" color="teal">
                            8x Fast Direct
                          </Badge>
                        )}
                      </Group>
                    </div>
                  </Group>
                  <Group gap={4} align="center" wrap="nowrap">
                    <Tooltip label="App Details">
                      <ActionIcon
                        size="sm"
                        variant="subtle"
                        color="gray"
                        onClick={(e) => {
                          e.stopPropagation();
                          setDetailApp(app);
                        }}
                      >
                        <IconInfoCircle size={16} />
                      </ActionIcon>
                    </Tooltip>
                    <Checkbox
                      checked={isSelected}
                      onChange={() => {}}
                      aria-label={`Select ${app.name}`}
                    />
                  </Group>
                </Group>
              </Card>
            );
          })}
        </SimpleGrid>

      {/* App Details Drawer */}
      <Drawer
        opened={Boolean(detailApp)}
        onClose={() => setDetailApp(null)}
        title={detailApp?.name ?? "Package Details"}
        position="right"
        size="md"
      >
        {detailApp && (
          <Stack gap="md">
            <Text size="sm" c="dimmed">
              {detailApp.description}
            </Text>

            <Paper withBorder p="sm">
              <Stack gap={6}>
                <Group justify="space-between">
                  <Text size="xs" c="dimmed">
                    Publisher
                  </Text>
                  <Text size="xs" fw={600}>
                    {detailApp.publisher}
                  </Text>
                </Group>
                <Group justify="space-between">
                  <Text size="xs" c="dimmed">
                    Category
                  </Text>
                  <Badge size="xs" variant="light">
                    {detailApp.category}
                  </Badge>
                </Group>
                <Group justify="space-between">
                  <Text size="xs" c="dimmed">
                    Estimated Size
                  </Text>
                  <Text size="xs" fw={600} className="tabular-nums">
                    {detailApp.estimatedSizeMb > 0
                      ? `~${detailApp.estimatedSizeMb} MB`
                      : "Dynamic (winget)"}
                  </Text>
                </Group>
                <Divider my={4} />
                <div>
                  <Text size="xs" c="dimmed" mb={2}>
                    Winget Package ID
                  </Text>
                  <Code block>{detailApp.wingetId}</Code>
                </div>
                {detailApp.silentArgs && (
                  <div>
                    <Text size="xs" c="dimmed" mb={2}>
                      Silent Install Flags
                    </Text>
                    <Code block>{detailApp.silentArgs}</Code>
                  </div>
                )}
                {detailApp.downloadUrl && (
                  <div>
                    <Text size="xs" c="dimmed" mb={2}>
                      Direct Accelerated URL
                    </Text>
                    <Code block>{detailApp.downloadUrl}</Code>
                  </div>
                )}
              </Stack>
            </Paper>

            <Button
              fullWidth
              variant={selectedIds.has(detailApp.id) ? "light" : "filled"}
              color={selectedIds.has(detailApp.id) ? "red" : "indigo"}
              onClick={() => toggleSelect(detailApp.id)}
            >
              {selectedIds.has(detailApp.id)
                ? "Remove from Selection"
                : "Add to Bundle Selection"}
            </Button>
          </Stack>
        )}
      </Drawer>

      {/* Bundle Installer Creator Drawer */}
      <Drawer
        opened={bundleDrawerOpen}
        onClose={() => setBundleDrawerOpen(false)}
        title="Create Multi-App Bundle Installer"
        position="right"
        size="lg"
      >
        <Stack gap="md">
          <Text size="sm">
            Package <strong>{selectedApps.length}</strong> selected programs into a
            one-click installer bundle (<Code>Install-All.cmd</Code> +{" "}
            <Code>Install-All.ps1</Code>) that auto-elevates and silently installs every
            selected app in sequence.
          </Text>

          {bundleCategoryChart.length > 0 && (
            <Paper withBorder p="sm">
              <Text size="xs" fw={700} mb="xs">
                Bundle Size by Category (Est. MB)
              </Text>
              <Group justify="center">
                <DonutChart
                  data={bundleCategoryChart}
                  size={150}
                  thickness={20}
                  withLabels
                  tooltipDataSource="segment"
                  chartLabel={`${totalEstimatedMb} MB`}
                />
              </Group>
            </Paper>
          )}

          <Switch
            checked={downloadOffline}
            onChange={(e) => setDownloadOffline(e.currentTarget.checked)}
            label="Download all installers offline into bundle (8-connection fast mode)"
            description="If unchecked, the generated script installs all selected apps live via winget."
          />

          <Divider label={`Selected Apps (${selectedApps.length})`} />

          <ScrollArea.Autosize mah={220}>
            <Stack gap={6}>
              {selectedApps.map((a) => (
                <Paper key={a.id} withBorder p="xs">
                  <Group justify="space-between">
                    <div>
                      <Text size="xs" fw={600}>
                        {a.name}
                      </Text>
                      <Text size="xs" c="dimmed" ff="monospace">
                        {a.wingetId}
                      </Text>
                    </div>
                    <Badge size="xs" variant="light">
                      {a.silentArgs ? "Silent Flags Ready" : "Winget Silent"}
                    </Badge>
                  </Group>
                </Paper>
              ))}
            </Stack>
          </ScrollArea.Autosize>

          {bundleResult && (
            <Alert icon={<IconCheck size={16} />} color="teal" title="Bundle Ready!">
              <Stack gap={6}>
                <Text size="xs">
                  Output Folder: <strong>{bundleResult.outputDir}</strong>
                </Text>
                <Text size="xs">
                  Downloaded Offline: {bundleResult.downloadedCount} · Winget Fallback:{" "}
                  {bundleResult.wingetFallbackCount}
                </Text>
                <Button
                  size="xs"
                  variant="light"
                  leftSection={<IconFolderOpen size={14} />}
                  onClick={() => openPathInExplorer(bundleResult.outputDir)}
                >
                  Open Bundle Folder in Explorer
                </Button>
              </Stack>
            </Alert>
          )}

          <Group justify="flex-end" mt="auto">
            <Button variant="subtle" onClick={() => setBundleDrawerOpen(false)}>
              Close
            </Button>
            <Button
              color="indigo"
              leftSection={<IconDownload size={16} />}
              loading={creatingBundle}
              onClick={handleCreateBundle}
            >
              Choose Folder & Build Installer
            </Button>
          </Group>
        </Stack>
      </Drawer>
    </Stack>
  );
}
