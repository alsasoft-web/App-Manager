"use client";

import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  ActionIcon,
  Affix,
  Alert,
  Avatar,
  Badge,
  Button,
  Checkbox,
  Code,
  Collapse,
  Divider,
  Drawer,
  Group,
  Paper,
  ScrollArea,
  SegmentedControl,
  Select,
  SimpleGrid,
  Stack,
  Table,
  Text,
  TextInput,
  ThemeIcon,
  Tooltip,
  Transition,
} from "@mantine/core";
import { BarChart, DonutChart } from "@mantine/charts";
import { modals } from "@mantine/modals";
import { notifications } from "@mantine/notifications";
import {
  IconAlertTriangle,
  IconArrowUpCircle,
  IconChartBar,
  IconCheck,
  IconDatabase,
  IconFolderOpen,
  IconFolderPlus,
  IconInfoCircle,
  IconRefresh,
  IconSearch,
  IconShieldCheck,
  IconTrash,
} from "@tabler/icons-react";
import type {
  InstalledProgram,
  LeftoverItem,
  RestorePointInfo,
  ScanResult,
} from "@/types/app";
import {
  batchUninstallPrograms,
  createSystemRestorePoint,
  detectProgramUpdates,
  formatBytes,
  getCachedScan,
  isTauriRuntime,
  listRestorePoints,
  openPathInExplorer,
  pickFolderDialog,
  removeLeftovers,
  saveScanCache,
  scanProgramLeftovers,
  scanPrograms,
  triggerSystemRestore,
  upgradeProgram,
} from "@/lib/tauri";

const SCOPE_COLORS: Record<string, string> = {
  Roaming: "indigo.6",
  Local: "cyan.6",
  LocalLow: "teal.6",
  ProgramData: "violet.6",
  Documents: "blue.6",
};

function formatMbReadable(mb: number): string {
  if (!mb || mb <= 0) return "0 MB";
  if (mb >= 1024) {
    const gb = mb / 1024;
    return `${gb >= 100 ? gb.toFixed(0) : gb.toFixed(1)} GB`;
  }
  return `${Math.round(mb)} MB`;
}

const AnalyticsCharts = React.memo(function AnalyticsCharts({
  storageDonutData,
  topAppsBarData,
}: {
  storageDonutData: { name: string; value: number; color: string }[];
  topAppsBarData: { name: string; "Install (MB)": number; "AppData (MB)": number }[];
}) {
  return (
    <SimpleGrid cols={{ base: 1, md: 2 }} spacing="sm">
      <Paper withBorder p="md">
        <Group justify="space-between" mb="xs">
          <div>
            <Text fw={700} size="sm">
              Storage Distribution
            </Text>
            <Text size="xs" c="dimmed">
              Installed programs vs. portable apps vs. AppData
            </Text>
          </div>
          <Badge variant="light" color="indigo">
            GB / MB Breakdown
          </Badge>
        </Group>
        <Group justify="center" gap="xl" py="xs" wrap="wrap">
          <DonutChart
            data={storageDonutData}
            size={170}
            thickness={24}
            tooltipDataSource="segment"
            valueFormatter={formatMbReadable}
            chartLabel="Footprint"
          />
          <Stack gap={8}>
            {storageDonutData.map((seg) => (
              <Group key={seg.name} gap="xs" justify="space-between" miw={190}>
                <Group gap={8}>
                  <div
                    style={{
                      width: 10,
                      height: 10,
                      borderRadius: 3,
                      backgroundColor: `var(--mantine-color-${seg.color.replace(".", "-")})`,
                    }}
                  />
                  <Text size="xs" c="dimmed">
                    {seg.name}
                  </Text>
                </Group>
                <Text size="xs" fw={700} className="tabular-nums">
                  {formatMbReadable(seg.value)}
                </Text>
              </Group>
            ))}
          </Stack>
        </Group>
      </Paper>

      <Paper withBorder p="md">
        <Group justify="space-between" mb="xs">
          <div>
            <Text fw={700} size="sm">
              Top 8 Largest Programs
            </Text>
            <Text size="xs" c="dimmed">
              Install size vs. AppData size
            </Text>
          </div>
          <Badge variant="light" color="cyan">
            GB / MB Stacked
          </Badge>
        </Group>
        <BarChart
          h={195}
          data={topAppsBarData}
          dataKey="name"
          type="stacked"
          series={[
            { name: "Install (MB)", label: "Install", color: "indigo.6" },
            { name: "AppData (MB)", label: "AppData", color: "cyan.6" },
          ]}
          valueFormatter={formatMbReadable}
          tickLine="y"
          withLegend
          legendProps={{ verticalAlign: "top", height: 28 }}
        />
      </Paper>
    </SimpleGrid>
  );
});

const ProgramRow = React.memo(function ProgramRow({
  prog,
  isSelected,
  isUpgrading,
  onToggle,
  onInspect,
  onUpgrade,
  onUninstall,
}: {
  prog: InstalledProgram;
  isSelected: boolean;
  isUpgrading: boolean;
  onToggle: (id: string) => void;
  onInspect: (prog: InstalledProgram) => void;
  onUpgrade: (prog: InstalledProgram) => void;
  onUninstall: (prog: InstalledProgram) => void;
}) {
  return (
    <Table.Tr bg={isSelected ? "var(--mantine-color-indigo-light)" : undefined}>
      <Table.Td>
        <Checkbox
          checked={isSelected}
          onChange={() => onToggle(prog.id)}
          aria-label={`Select ${prog.name}`}
        />
      </Table.Td>
      <Table.Td style={{ cursor: "pointer" }} onClick={() => onInspect(prog)}>
        <Group gap="sm" wrap="nowrap">
          <Avatar
            src={prog.iconDataUrl ?? undefined}
            size={32}
            radius="sm"
            color={prog.sourceType === "Portable" ? "orange" : "indigo"}
          >
            {prog.name.slice(0, 2).toUpperCase()}
          </Avatar>
          <div style={{ minWidth: 0 }}>
            <Text fw={600} size="sm" lineClamp={1}>
              {prog.name}
            </Text>
            <Text size="xs" c="dimmed" lineClamp={1}>
              {prog.publisher || "Unknown Publisher"}
            </Text>
          </div>
        </Group>
      </Table.Td>
      <Table.Td>
        <Group gap={4}>
          <Badge
            size="xs"
            variant="light"
            color={
              prog.sourceType === "Portable"
                ? "orange"
                : prog.sourceType === "WindowsApp"
                ? "teal"
                : "indigo"
            }
          >
            {prog.sourceType === "WindowsApp" ? "Windows App" : prog.sourceType}
          </Badge>
          {prog.isOrphaned && (
            <Tooltip label="Program files were manually deleted; registry & AppData entry remains">
              <Badge size="xs" variant="light" color="red">
                Orphaned
              </Badge>
            </Tooltip>
          )}
        </Group>
      </Table.Td>
      <Table.Td>
        <Group gap={6}>
          <Text size="xs" ff="monospace">
            {prog.version || "—"}
          </Text>
          {prog.availableUpdateVersion && (
            <Badge size="xs" color="yellow" variant="filled">
              → {prog.availableUpdateVersion}
            </Badge>
          )}
        </Group>
      </Table.Td>
      <Table.Td>
        <Text size="xs" className="tabular-nums">
          {formatBytes(prog.installSizeBytes)}
        </Text>
      </Table.Td>
      <Table.Td>
        <Group gap={6}>
          <Text
            size="xs"
            className="tabular-nums"
            c={prog.appdataSizeBytes > 0 ? "cyan" : "dimmed"}
            fw={prog.appdataSizeBytes > 0 ? 600 : 400}
          >
            {formatBytes(prog.appdataSizeBytes)}
          </Text>
          {prog.appdataFolders.length > 0 && (
            <Badge
              size="xs"
              variant="dot"
              color="cyan"
              style={{ cursor: "pointer" }}
              onClick={() => onInspect(prog)}
            >
              {prog.appdataFolders.length}
            </Badge>
          )}
        </Group>
      </Table.Td>
      <Table.Td>
        <Text size="xs" fw={700} className="tabular-nums">
          {formatBytes(prog.totalSizeBytes)}
        </Text>
      </Table.Td>
      <Table.Td>
        <Group gap={4} justify="flex-end" wrap="nowrap">
          {prog.availableUpdateVersion && prog.wingetId && (
            <Tooltip label={`Update to ${prog.availableUpdateVersion}`}>
              <ActionIcon
                size="sm"
                variant="light"
                color="yellow"
                loading={isUpgrading}
                onClick={() => onUpgrade(prog)}
              >
                <IconArrowUpCircle size={15} />
              </ActionIcon>
            </Tooltip>
          )}
          <Tooltip label="Inspect Details, Charts & AppData">
            <ActionIcon
              size="sm"
              variant="light"
              color="cyan"
              onClick={() => onInspect(prog)}
            >
              <IconFolderOpen size={15} />
            </ActionIcon>
          </Tooltip>
          <Tooltip label="Uninstall & Scan Leftovers">
            <ActionIcon
              size="sm"
              variant="light"
              color="red"
              onClick={() => onUninstall(prog)}
            >
              <IconTrash size={15} />
            </ActionIcon>
          </Tooltip>
        </Group>
      </Table.Td>
    </Table.Tr>
  );
});

export default function InstalledAppsTab() {
  const [scanResult, setScanResult] = useState<ScanResult | null>(null);
  const [isScanning, setIsScanning] = useState(false);
  const [isBgRefreshing, setIsBgRefreshing] = useState(false);
  const [showBrowserNotice, setShowBrowserNotice] = useState(false);
  const [extraPortableDirs, setExtraPortableDirs] = useState<string[]>([]);
  const [search, setSearch] = useState("");
  const [filterType, setFilterType] = useState("all");
  const [sortBy, setSortBy] = useState("totalSize");
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [showCharts, setShowCharts] = useState(true);

  useEffect(() => {
    try {
      const saved = localStorage.getItem("app-manager-show-charts");
      if (saved === "false") setShowCharts(false);
    } catch {
      // Ignore storage errors
    }
  }, []);

  const toggleCharts = useCallback(() => {
    setShowCharts((prev) => {
      const next = !prev;
      try {
        localStorage.setItem("app-manager-show-charts", String(next));
      } catch {
        // Ignore storage errors
      }
      return next;
    });
  }, []);

  const [isCheckingUpdates, setIsCheckingUpdates] = useState(false);
  const [isCreatingRestore, setIsCreatingRestore] = useState(false);
  const [isUninstalling, setIsUninstalling] = useState(false);
  const [upgradingId, setUpgradingId] = useState<string | null>(null);

  // Details Drawer
  const [inspectProgram, setInspectProgram] = useState<InstalledProgram | null>(null);

  // Leftovers Drawer
  const [leftovers, setLeftovers] = useState<LeftoverItem[]>([]);
  const [leftoverDrawerOpen, setLeftoverDrawerOpen] = useState(false);
  const [isCleaningLeftovers, setIsCleaningLeftovers] = useState(false);

  // Restore Points Drawer
  const [rpDrawerOpen, setRpDrawerOpen] = useState(false);
  const [restorePoints, setRestorePoints] = useState<RestorePointInfo[]>([]);
  const [loadingRestorePoints, setLoadingRestorePoints] = useState(false);
  const [customRpDesc, setCustomRpDesc] = useState("");

  const handleRescan = useCallback(
    async (dirsOverride?: string[], silentBg = false) => {
      if (!isTauriRuntime()) return;
      if (silentBg) {
        setIsBgRefreshing(true);
      } else {
        setIsScanning(true);
      }
      try {
        const res = await scanPrograms(dirsOverride ?? extraPortableDirs);
        setScanResult(res);
        if (!silentBg) {
          notifications.show({
            title: "PC Scan Complete",
            message: `Found ${res.totalInstalled} installed & ${res.totalPortable} portable apps in ${res.scanDurationMs} ms.`,
            color: "teal",
          });
        }
      } catch (err) {
        if (!silentBg) {
          notifications.show({
            title: "Scan Failed",
            message: String(err),
            color: "red",
          });
        }
      } finally {
        setIsScanning(false);
        setIsBgRefreshing(false);
      }
    },
    [extraPortableDirs]
  );

  useEffect(() => {
    if (!isTauriRuntime()) {
      setShowBrowserNotice(true);
      return;
    }

    let cancelled = false;
    (async () => {
      let hasCache = false;
      try {
        const cached = await getCachedScan();
        if (!cancelled && cached && cached.programs.length > 0) {
          setScanResult(cached);
          hasCache = true;
        }
      } catch {
        // Ignore cache read failure
      }
      if (!cancelled) {
        // Always refresh in background so newly installed/removed apps appear automatically
        handleRescan([], hasCache);
      }
    })();

    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const programs = useMemo(() => scanResult?.programs ?? [], [scanResult]);

  const filteredPrograms = useMemo(() => {
    const q = search.trim().toLowerCase();
    const list = programs.filter((p) => {
      if (filterType === "installed" && p.sourceType !== "Installed") return false;
      if (filterType === "portable" && p.sourceType !== "Portable") return false;
      if (filterType === "windowsapps" && p.sourceType !== "WindowsApp") return false;
      if (filterType === "orphaned" && !p.isOrphaned) return false;
      if (filterType === "updates" && !p.availableUpdateVersion) return false;
      if (!q) return true;
      return (
        p.name.toLowerCase().includes(q) ||
        p.publisher.toLowerCase().includes(q) ||
        p.installLocation.toLowerCase().includes(q)
      );
    });

    list.sort((a, b) => {
      if (sortBy === "name") return a.name.localeCompare(b.name);
      if (sortBy === "installSize") return b.installSizeBytes - a.installSizeBytes;
      if (sortBy === "appdataSize") return b.appdataSizeBytes - a.appdataSizeBytes;
      return b.totalSizeBytes - a.totalSizeBytes;
    });
    return list;
  }, [programs, search, filterType, sortBy]);

  const selectedPrograms = useMemo(
    () => programs.filter((p) => selectedIds.has(p.id)),
    [programs, selectedIds]
  );

  const selectedTotalBytes = useMemo(
    () => selectedPrograms.reduce((acc, p) => acc + p.totalSizeBytes, 0),
    [selectedPrograms]
  );

  const updatesCount = useMemo(
    () => programs.filter((p) => Boolean(p.availableUpdateVersion)).length,
    [programs]
  );

  const orphanedCount = useMemo(
    () => programs.filter((p) => p.isOrphaned).length,
    [programs]
  );

  const windowsAppsCount = useMemo(
    () => programs.filter((p) => p.sourceType === "WindowsApp").length,
    [programs]
  );

  // Chart Data: Overall Storage Breakdown (in MB)
  const storageDonutData = useMemo(() => {
    const installedBytes = programs
      .filter((p) => p.sourceType === "Installed")
      .reduce((a, p) => a + p.installSizeBytes, 0);
    const portableBytes = programs
      .filter((p) => p.sourceType === "Portable")
      .reduce((a, p) => a + p.installSizeBytes, 0);
    const appdataBytes = scanResult?.totalAppdataBytes ?? 0;

    const toMb = (b: number) => Math.round(b / (1024 * 1024));
    return [
      { name: "Installed Programs", value: toMb(installedBytes), color: "indigo.6" },
      { name: "Portable Apps", value: toMb(portableBytes), color: "orange.6" },
      { name: "AppData & User Data", value: toMb(appdataBytes), color: "cyan.6" },
    ].filter((d) => d.value > 0);
  }, [programs, scanResult]);

  // Chart Data: Top 8 Largest Programs (Install vs AppData in MB)
  const topAppsBarData = useMemo(() => {
    return [...programs]
      .sort((a, b) => b.totalSizeBytes - a.totalSizeBytes)
      .slice(0, 8)
      .map((p) => ({
        name: p.name.length > 16 ? `${p.name.slice(0, 15)}…` : p.name,
        "Install (MB)": Math.round(p.installSizeBytes / (1024 * 1024)),
        "AppData (MB)": Math.round(p.appdataSizeBytes / (1024 * 1024)),
      }));
  }, [programs]);

  // Chart Data inside Program Details Drawer: AppData by Scope
  const inspectAppdataChart = useMemo(() => {
    if (!inspectProgram) return [];
    const byScope: Record<string, number> = {};
    inspectProgram.appdataFolders.forEach((f) => {
      byScope[f.scope] = (byScope[f.scope] || 0) + f.sizeBytes;
    });
    return Object.entries(byScope).map(([scope, bytes]) => ({
      name: scope,
      value: Math.max(1, Math.round(bytes / (1024 * 1024))),
      color: SCOPE_COLORS[scope] || "blue.6",
    }));
  }, [inspectProgram]);

  const handleAddPortableFolder = async () => {
    try {
      const folder = await pickFolderDialog("Select Folder Containing Portable Programs");
      if (!folder) return;
      if (!extraPortableDirs.includes(folder)) {
        const updated = [...extraPortableDirs, folder];
        setExtraPortableDirs(updated);
        await handleRescan(updated);
      }
    } catch (err) {
      notifications.show({
        title: "Folder Selection Error",
        message: String(err),
        color: "red",
      });
    }
  };

  const handleCheckUpdates = async () => {
    if (!scanResult) return;
    setIsCheckingUpdates(true);
    try {
      const updates = await detectProgramUpdates();
      const updatedPrograms = scanResult.programs.map((prog) => {
        const pLower = prog.name.toLowerCase();
        const match = updates.find((u) => {
          const uLower = u.name.toLowerCase();
          return (
            uLower === pLower ||
            (uLower.length >= 4 && pLower.includes(uLower)) ||
            (pLower.length >= 4 && uLower.includes(pLower))
          );
        });
        if (match) {
          return {
            ...prog,
            availableUpdateVersion: match.availableVersion,
            wingetId: match.wingetId,
          };
        }
        return prog;
      });
      const nextResult = { ...scanResult, programs: updatedPrograms };
      setScanResult(nextResult);
      await saveScanCache(nextResult).catch(() => {});
      notifications.show({
        title: "Update Check Complete",
        message: `Detected ${updates.length} available updates via winget.`,
        color: updates.length > 0 ? "indigo" : "teal",
      });
    } catch (err) {
      notifications.show({
        title: "Update Check Error",
        message: String(err),
        color: "orange",
      });
    } finally {
      setIsCheckingUpdates(false);
    }
  };

  const handleUpgradeSingle = useCallback(
    async (prog: InstalledProgram) => {
      if (!prog.wingetId) return;
      setUpgradingId(prog.id);
      try {
        const msg = await upgradeProgram(prog.wingetId);
        notifications.show({ title: "Updated", message: msg, color: "teal" });
        await handleRescan();
      } catch (err) {
        notifications.show({ title: "Update Failed", message: String(err), color: "red" });
      } finally {
        setUpgradingId(null);
      }
    },
    [handleRescan]
  );

  const handleCreateRestorePoint = async (customLabel?: string): Promise<boolean> => {
    setIsCreatingRestore(true);
    try {
      const label =
        customLabel?.trim() || `AppManager Backup ${new Date().toLocaleString()}`;
      const msg = await createSystemRestorePoint(label);
      notifications.show({
        title: "Restore Point Created",
        message: msg,
        color: "teal",
      });
      if (rpDrawerOpen) {
        await handleLoadRestorePoints();
      }
      return true;
    } catch (err) {
      notifications.show({
        title: "Restore Point Failed",
        message: String(err),
        color: "orange",
      });
      return false;
    } finally {
      setIsCreatingRestore(false);
    }
  };

  const handleLoadRestorePoints = async () => {
    setLoadingRestorePoints(true);
    try {
      const list = await listRestorePoints();
      setRestorePoints(list);
    } catch (err) {
      notifications.show({
        title: "Could Not Load Restore Points",
        message: String(err),
        color: "orange",
      });
    } finally {
      setLoadingRestorePoints(false);
    }
  };

  const openRestorePointsDrawer = () => {
    setRpDrawerOpen(true);
    handleLoadRestorePoints();
  };

  const confirmTriggerRestore = (rp: RestorePointInfo) => {
    modals.openConfirmModal({
      title: `Restore Windows to #${rp.sequenceNumber}?`,
      centered: true,
      children: (
        <Stack gap="xs">
          <Alert icon={<IconAlertTriangle size={16} />} color="orange" variant="light">
            Windows will restore system files, drivers, and registry settings to{" "}
            <strong>{rp.creationTime}</strong> and will <strong>restart your PC</strong>{" "}
            to complete the rollback.
          </Alert>
          <Text size="sm">
            Restore Point: <strong>{rp.description}</strong>
          </Text>
        </Stack>
      ),
      labels: { confirm: "Start System Restore", cancel: "Cancel" },
      confirmProps: { color: "orange" },
      onConfirm: async () => {
        try {
          const msg = await triggerSystemRestore(rp.sequenceNumber);
          notifications.show({
            title: "System Restore Triggered",
            message: msg,
            color: "teal",
          });
        } catch (err) {
          notifications.show({
            title: "System Restore Error",
            message: String(err),
            color: "red",
          });
        }
      },
    });
  };

  const executeBatchUninstall = async (
    targets: InstalledProgram[],
    withRestorePoint: boolean
  ) => {
    if (targets.length === 0) return;
    setIsUninstalling(true);
    try {
      if (withRestorePoint) {
        await handleCreateRestorePoint();
      }
      const outcomes = await batchUninstallPrograms(targets);
      const allLeftovers: LeftoverItem[] = [];
      outcomes.forEach((o) => {
        allLeftovers.push(...o.leftovers);
      });

      const okCount = outcomes.filter((o) => o.success).length;
      notifications.show({
        title: "Batch Uninstall Finished",
        message: `${okCount}/${outcomes.length} uninstallers completed. Found ${allLeftovers.length} leftover files/registry items.`,
        color: "indigo",
      });

      setSelectedIds(new Set());
      if (allLeftovers.length > 0) {
        setLeftovers(allLeftovers);
        setLeftoverDrawerOpen(true);
      } else {
        await handleRescan();
      }
    } catch (err) {
      notifications.show({
        title: "Uninstall Error",
        message: String(err),
        color: "red",
      });
    } finally {
      setIsUninstalling(false);
    }
  };

  const confirmUninstall = (targets: InstalledProgram[], withRestorePoint: boolean) => {
    const totalBytes = targets.reduce((acc, p) => acc + p.totalSizeBytes, 0);
    modals.openConfirmModal({
      title: withRestorePoint
        ? "Create Restore Point & Uninstall Programs"
        : "Confirm Program Uninstall",
      centered: true,
      children: (
        <Stack gap="xs">
          <Text size="sm">
            You are about to uninstall <strong>{targets.length}</strong>{" "}
            {targets.length === 1 ? "program" : "programs"} (total footprint{" "}
            <strong>{formatBytes(totalBytes)}</strong>).
          </Text>
          {withRestorePoint && (
            <Alert icon={<IconShieldCheck size={16} />} color="teal" variant="light">
              A Windows System Restore Point will be created before running the
              uninstallers.
            </Alert>
          )}
          <ScrollArea.Autosize mah={150}>
            <Stack gap={4}>
              {targets.map((t) => (
                <Text key={t.id} size="xs" c="dimmed">
                  • {t.name} ({formatBytes(t.totalSizeBytes)})
                </Text>
              ))}
            </Stack>
          </ScrollArea.Autosize>
          <Text size="xs" c="dimmed">
            After uninstalling, App Manager will automatically scan for leftover files,
            AppData folders, and Windows Registry keys.
          </Text>
        </Stack>
      ),
      labels: {
        confirm: withRestorePoint
          ? "Create Restore Point & Uninstall"
          : "Uninstall Now",
        cancel: "Cancel",
      },
      confirmProps: { color: "red" },
      onConfirm: () => executeBatchUninstall(targets, withRestorePoint),
    });
  };

  const handleDeepLeftoverScan = async (prog: InstalledProgram) => {
    try {
      const found = await scanProgramLeftovers(prog);
      setLeftovers(found);
      setLeftoverDrawerOpen(true);
    } catch (err) {
      notifications.show({
        title: "Leftover Scan Error",
        message: String(err),
        color: "red",
      });
    }
  };

  const confirmShredLeftovers = () => {
    const selected = leftovers.filter((l) => l.selected);
    if (selected.length === 0) return;

    const regCount = selected.filter((l) => l.kind === "RegistryKey").length;
    const fsCount = selected.length - regCount;

    modals.openConfirmModal({
      title: "Confirm Permanent Leftover Removal",
      centered: true,
      children: (
        <Stack gap="xs">
          <Alert icon={<IconAlertTriangle size={16} />} color="red" variant="light">
            This will permanently delete <strong>{fsCount}</strong> files/folders and{" "}
            <strong>{regCount}</strong> Windows Registry keys.
          </Alert>
          <Text size="xs" c="dimmed">
            Make sure you have unchecked any user data or settings you wish to preserve.
          </Text>
        </Stack>
      ),
      labels: { confirm: `Shred ${selected.length} Items`, cancel: "Cancel" },
      confirmProps: { color: "red" },
      onConfirm: async () => {
        setIsCleaningLeftovers(true);
        try {
          const logs = await removeLeftovers(leftovers);
          notifications.show({
            title: "Leftovers Cleaned",
            message: `Processed ${logs.length} leftover items.`,
            color: "teal",
          });
          setLeftoverDrawerOpen(false);
          await handleRescan();
        } catch (err) {
          notifications.show({
            title: "Cleanup Failed",
            message: String(err),
            color: "red",
          });
        } finally {
          setIsCleaningLeftovers(false);
        }
      },
    });
  };

  const toggleSelectAllVisible = () => {
    if (
      filteredPrograms.length > 0 &&
      filteredPrograms.every((p) => selectedIds.has(p.id))
    ) {
      const next = new Set(selectedIds);
      filteredPrograms.forEach((p) => next.delete(p.id));
      setSelectedIds(next);
    } else {
      const next = new Set(selectedIds);
      filteredPrograms.forEach((p) => next.add(p.id));
      setSelectedIds(next);
    }
  };

  const toggleOne = useCallback((id: string) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }, []);

  const handleInspect = useCallback((prog: InstalledProgram) => {
    setInspectProgram(prog);
  }, []);

  const handleUninstallSingle = useCallback((prog: InstalledProgram) => {
    confirmUninstall([prog], false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <Stack gap="md">
      {showBrowserNotice && (
        <Alert
          color="indigo"
          variant="light"
          icon={<IconInfoCircle size={16} />}
          title="Browser Preview Mode"
        >
          You are viewing the Next.js + Mantine UI in a browser. Run{" "}
          <Code>npm run tauri dev</Code> to scan your Windows Registry, portable apps,
          AppData folders, and create restore points.
        </Alert>
      )}

      {/* KPI Summary Cards */}
      <SimpleGrid cols={{ base: 2, sm: 4 }} spacing="sm">
        <Paper withBorder p="md" className="app-card-hover">
          <Group justify="space-between" align="flex-start">
            <div>
              <Text size="xs" c="dimmed" fw={600} tt="uppercase">
                Programs Found
              </Text>
              <Text size="xl" fw={800} className="tabular-nums" mt={4}>
                {programs.length}
              </Text>
              <Text size="xs" c="dimmed" mt={2}>
                {scanResult?.totalInstalled ?? 0} Installed ·{" "}
                {scanResult?.totalPortable ?? 0} Portable
              </Text>
            </div>
            <ThemeIcon variant="light" color="indigo" size="lg">
              <IconDatabase size={18} />
            </ThemeIcon>
          </Group>
        </Paper>

        <Paper withBorder p="md" className="app-card-hover">
          <Group justify="space-between" align="flex-start">
            <div>
              <Text size="xs" c="dimmed" fw={600} tt="uppercase">
                Program Files Size
              </Text>
              <Text size="xl" fw={800} className="tabular-nums" mt={4}>
                {formatBytes(scanResult?.totalInstallBytes ?? 0)}
              </Text>
              <Text size="xs" c="dimmed" mt={2}>
                Base executables & assets
              </Text>
            </div>
            <ThemeIcon variant="light" color="blue" size="lg">
              <IconFolderOpen size={18} />
            </ThemeIcon>
          </Group>
        </Paper>

        <Paper withBorder p="md" className="app-card-hover">
          <Group justify="space-between" align="flex-start">
            <div>
              <Text size="xs" c="dimmed" fw={600} tt="uppercase">
                AppData Footprint
              </Text>
              <Text size="xl" fw={800} c="cyan" className="tabular-nums" mt={4}>
                {formatBytes(scanResult?.totalAppdataBytes ?? 0)}
              </Text>
              <Text size="xs" c="dimmed" mt={2}>
                Roaming, Local & ProgramData
              </Text>
            </div>
            <ThemeIcon variant="light" color="cyan" size="lg">
              <IconChartBar size={18} />
            </ThemeIcon>
          </Group>
        </Paper>

        <Paper withBorder p="md" className="app-card-hover">
          <Group justify="space-between" align="flex-start">
            <div>
              <Text size="xs" c="dimmed" fw={600} tt="uppercase">
                Updates Available
              </Text>
              <Text
                size="xl"
                fw={800}
                c={updatesCount > 0 ? "yellow" : "teal"}
                className="tabular-nums"
                mt={4}
              >
                {updatesCount}
              </Text>
              <Text size="xs" c="dimmed" mt={2}>
                {updatesCount > 0 ? "Ready to upgrade" : "Run Check Updates"}
              </Text>
            </div>
            <ThemeIcon
              variant="light"
              color={updatesCount > 0 ? "yellow" : "teal"}
              size="lg"
            >
              <IconArrowUpCircle size={18} />
            </ThemeIcon>
          </Group>
        </Paper>
      </SimpleGrid>

      {/* Storage & AppData Analytics Charts */}
      {showCharts && programs.length > 0 && (
        <AnalyticsCharts
          storageDonutData={storageDonutData}
          topAppsBarData={topAppsBarData}
        />
      )}

      {/* Toolbar */}
      <Paper withBorder p="sm">
        <Group justify="space-between" wrap="wrap" gap="sm">
          <Group gap="xs" wrap="wrap" style={{ flex: 1 }}>
            <TextInput
              placeholder="Search programs, publishers, or paths..."
              leftSection={<IconSearch size={16} />}
              value={search}
              onChange={(e) => setSearch(e.currentTarget.value)}
              style={{ minWidth: 230, flex: 1, maxWidth: 320 }}
            />
            <SegmentedControl
              size="xs"
              value={filterType}
              onChange={setFilterType}
              data={[
                { label: "All", value: "all" },
                { label: "Installed", value: "installed" },
                { label: `Windows Apps (${windowsAppsCount})`, value: "windowsapps" },
                { label: "Portable", value: "portable" },
                { label: `Orphaned (${orphanedCount})`, value: "orphaned" },
                { label: `Updates (${updatesCount})`, value: "updates" },
              ]}
            />
            <Select
              size="xs"
              value={sortBy}
              onChange={(v) => setSortBy(v || "totalSize")}
              data={[
                { label: "Sort: Total Size", value: "totalSize" },
                { label: "Sort: Install Size", value: "installSize" },
                { label: "Sort: AppData Size", value: "appdataSize" },
                { label: "Sort: Name (A-Z)", value: "name" },
              ]}
              w={170}
            />
          </Group>

          <Group gap="xs">
            {isBgRefreshing && (
              <Badge size="sm" variant="dot" color="cyan">
                Syncing in background...
              </Badge>
            )}
            <Button
              size="xs"
              variant={showCharts ? "light" : "default"}
              color="indigo"
              leftSection={<IconChartBar size={15} />}
              onClick={toggleCharts}
            >
              {showCharts ? "Hide Charts" : "Show Charts"}
            </Button>
            <Button
              size="xs"
              variant="default"
              leftSection={<IconFolderPlus size={15} />}
              onClick={handleAddPortableFolder}
            >
              Add Portable Folder
            </Button>
            <Button
              size="xs"
              variant="light"
              color="teal"
              leftSection={<IconShieldCheck size={15} />}
              onClick={openRestorePointsDrawer}
            >
              Restore Points
            </Button>
            <Button
              size="xs"
              variant="light"
              color="indigo"
              leftSection={<IconArrowUpCircle size={15} />}
              loading={isCheckingUpdates}
              onClick={handleCheckUpdates}
            >
              Check Updates
            </Button>
            <Button
              size="xs"
              color="indigo"
              leftSection={<IconRefresh size={15} />}
              loading={isScanning}
              onClick={() => handleRescan()}
            >
              Rescan PC
            </Button>
          </Group>
        </Group>
      </Paper>

      {/* Floating Hover Action Card when 1+ programs are selected */}
      <Affix position={{ bottom: 20, left: "50%" }} style={{ transform: "translateX(-50%)" }} zIndex={300}>
        <Transition mounted={selectedPrograms.length > 0} transition="slide-up" duration={180}>
          {(styles) => (
            <Paper
              style={{
                ...styles,
                borderColor: "var(--mantine-color-indigo-6)",
                boxShadow: "0 12px 32px rgba(0, 0, 0, 0.45)",
                minWidth: 580,
                maxWidth: "92vw",
              }}
              withBorder
              p="sm"
              radius="lg"
            >
              <Group justify="space-between" wrap="wrap" gap="sm">
                <Group gap="sm">
                  <Badge size="lg" color="indigo" variant="filled">
                    {selectedPrograms.length} Selected
                  </Badge>
                  <Text size="sm" fw={600} className="tabular-nums">
                    {formatBytes(selectedTotalBytes)}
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
                    color="indigo"
                    leftSection={<IconArrowUpCircle size={15} />}
                    loading={isCheckingUpdates}
                    onClick={handleCheckUpdates}
                  >
                    Check Updates
                  </Button>
                  <Button
                    size="xs"
                    variant="light"
                    color="red"
                    leftSection={<IconTrash size={15} />}
                    loading={isUninstalling}
                    onClick={() => confirmUninstall(selectedPrograms, false)}
                  >
                    Uninstall ({selectedPrograms.length})
                  </Button>
                  <Button
                    size="xs"
                    color="red"
                    leftSection={<IconShieldCheck size={15} />}
                    loading={isUninstalling}
                    onClick={() => confirmUninstall(selectedPrograms, true)}
                  >
                    Restore Point & Uninstall
                  </Button>
                </Group>
              </Group>
            </Paper>
          )}
        </Transition>
      </Affix>

      {/* Programs Table */}
      <Paper withBorder>
        <Table striped highlightOnHover stickyHeader>
            <Table.Thead>
              <Table.Tr>
                <Table.Th w={40}>
                  <Checkbox
                    checked={
                      filteredPrograms.length > 0 &&
                      filteredPrograms.every((p) => selectedIds.has(p.id))
                    }
                    indeterminate={
                      filteredPrograms.some((p) => selectedIds.has(p.id)) &&
                      !filteredPrograms.every((p) => selectedIds.has(p.id))
                    }
                    onChange={toggleSelectAllVisible}
                    aria-label="Select all visible programs"
                  />
                </Table.Th>
                <Table.Th>Program</Table.Th>
                <Table.Th>Type</Table.Th>
                <Table.Th>Version</Table.Th>
                <Table.Th>Install Size</Table.Th>
                <Table.Th>AppData Size</Table.Th>
                <Table.Th>Total Size</Table.Th>
                <Table.Th ta="right">Actions</Table.Th>
              </Table.Tr>
            </Table.Thead>
            <Table.Tbody>
              {filteredPrograms.map((prog) => (
                <ProgramRow
                  key={prog.id}
                  prog={prog}
                  isSelected={selectedIds.has(prog.id)}
                  isUpgrading={upgradingId === prog.id}
                  onToggle={toggleOne}
                  onInspect={handleInspect}
                  onUpgrade={handleUpgradeSingle}
                  onUninstall={handleUninstallSingle}
                />
              ))}
              {filteredPrograms.length === 0 && (
                <Table.Tr>
                  <Table.Td colSpan={8}>
                    <Text ta="center" c="dimmed" py="xl" size="sm">
                      {isScanning
                        ? "Scanning installed programs, portable apps, and AppData sizes..."
                        : "No programs match your filter."}
                    </Text>
                  </Table.Td>
                </Table.Tr>
              )}
            </Table.Tbody>
          </Table>
      </Paper>

      {/* Program Details, AppData Chart & Leftover Drawer */}
      <Drawer
        opened={Boolean(inspectProgram)}
        onClose={() => setInspectProgram(null)}
        title={
          <Group gap="xs">
            {inspectProgram && (
              <Avatar
                src={inspectProgram.iconDataUrl ?? undefined}
                size={28}
                radius="sm"
                color={inspectProgram.sourceType === "Portable" ? "orange" : "indigo"}
              >
                {inspectProgram.name.slice(0, 2).toUpperCase()}
              </Avatar>
            )}
            <Text fw={700}>{inspectProgram?.name ?? "Program Details"}</Text>
            {inspectProgram && (
              <Badge
                size="xs"
                color={inspectProgram.sourceType === "Portable" ? "orange" : "indigo"}
              >
                {inspectProgram.sourceType}
              </Badge>
            )}
          </Group>
        }
        position="right"
        size="lg"
      >
        {inspectProgram && (
          <Stack gap="md">
            <SimpleGrid cols={3} spacing="xs">
              <Paper withBorder p="xs">
                <Text size="xs" c="dimmed">
                  Install Size
                </Text>
                <Text fw={700} size="sm" className="tabular-nums">
                  {formatBytes(inspectProgram.installSizeBytes)}
                </Text>
              </Paper>
              <Paper withBorder p="xs">
                <Text size="xs" c="dimmed">
                  AppData Size
                </Text>
                <Text fw={700} size="sm" c="cyan" className="tabular-nums">
                  {formatBytes(inspectProgram.appdataSizeBytes)}
                </Text>
              </Paper>
              <Paper withBorder p="xs">
                <Text size="xs" c="dimmed">
                  Total Footprint
                </Text>
                <Text fw={700} size="sm" className="tabular-nums">
                  {formatBytes(inspectProgram.totalSizeBytes)}
                </Text>
              </Paper>
            </SimpleGrid>

            <Paper withBorder p="sm">
              <Stack gap={6}>
                <Group justify="space-between">
                  <Text size="xs" c="dimmed">
                    Publisher
                  </Text>
                  <Text size="xs" fw={600}>
                    {inspectProgram.publisher || "Unknown"}
                  </Text>
                </Group>
                <Group justify="space-between">
                  <Text size="xs" c="dimmed">
                    Version
                  </Text>
                  <Text size="xs" ff="monospace">
                    {inspectProgram.version || "—"}
                  </Text>
                </Group>
                {inspectProgram.installLocation && (
                  <div>
                    <Text size="xs" c="dimmed" mb={2}>
                      Install Location
                    </Text>
                    <Code block>{inspectProgram.installLocation}</Code>
                  </div>
                )}
                {inspectProgram.registryKeyPath && (
                  <div>
                    <Text size="xs" c="dimmed" mb={2}>
                      Registry Key
                    </Text>
                    <Code block>{inspectProgram.registryKeyPath}</Code>
                  </div>
                )}
                <Group gap="xs" mt="xs">
                  {inspectProgram.installLocation && (
                    <Button
                      size="xs"
                      variant="light"
                      leftSection={<IconFolderOpen size={14} />}
                      onClick={() => openPathInExplorer(inspectProgram.installLocation)}
                    >
                      Open Install Folder
                    </Button>
                  )}
                  <Button
                    size="xs"
                    variant="light"
                    color="red"
                    leftSection={<IconSearch size={14} />}
                    onClick={() => handleDeepLeftoverScan(inspectProgram)}
                  >
                    Deep Leftover & Registry Scan
                  </Button>
                  <Button
                    size="xs"
                    color="red"
                    leftSection={<IconTrash size={14} />}
                    onClick={() => confirmUninstall([inspectProgram], false)}
                  >
                    Uninstall
                  </Button>
                </Group>
              </Stack>
            </Paper>

            {inspectAppdataChart.length > 0 && (
              <Paper withBorder p="sm">
                <Text size="xs" fw={700} mb="xs">
                  AppData Breakdown by Scope (MB)
                </Text>
                <Group justify="center">
                  <DonutChart
                    data={inspectAppdataChart}
                    size={150}
                    thickness={20}
                    withLabels
                    tooltipDataSource="segment"
                  />
                </Group>
              </Paper>
            )}

            <Divider
              label={`AppData & User Data Folders (${inspectProgram.appdataFolders.length})`}
            />

            {inspectProgram.appdataFolders.length === 0 ? (
              <Text size="sm" c="dimmed">
                No matching AppData folders detected for this program.
              </Text>
            ) : (
              <Stack gap="xs">
                {inspectProgram.appdataFolders.map((af) => (
                  <Paper key={af.path} withBorder p="xs">
                    <Group justify="space-between" wrap="nowrap">
                      <div style={{ minWidth: 0 }}>
                        <Group gap={6}>
                          <Badge size="xs" color="cyan" variant="light">
                            {af.scope}
                          </Badge>
                          <Text size="xs" fw={700} className="tabular-nums">
                            {formatBytes(af.sizeBytes)}
                          </Text>
                        </Group>
                        <Text size="xs" c="dimmed" truncate>
                          {af.path}
                        </Text>
                      </div>
                      <Tooltip label="Open in Explorer">
                        <ActionIcon
                          size="sm"
                          variant="subtle"
                          onClick={() => openPathInExplorer(af.path)}
                        >
                          <IconFolderOpen size={15} />
                        </ActionIcon>
                      </Tooltip>
                    </Group>
                  </Paper>
                ))}
              </Stack>
            )}
          </Stack>
        )}
      </Drawer>

      {/* Deep Leftover & Registry Cleaner Drawer */}
      <Drawer
        opened={leftoverDrawerOpen}
        onClose={() => setLeftoverDrawerOpen(false)}
        title="Deep Leftover & Registry Scanner"
        position="right"
        size="lg"
      >
        <Stack gap="sm">
          <Alert color="red" variant="light" icon={<IconAlertTriangle size={16} />}>
            Review leftover files, AppData folders, shortcuts, and Windows Registry
            keys below. Uncheck anything you want to keep before shredding.
          </Alert>

          {leftovers.length > 0 && (
            <Group justify="space-between" px={2}>
              <Checkbox
                size="xs"
                label={`Select all (${leftovers.filter((l) => l.selected).length}/${leftovers.length})`}
                checked={leftovers.every((l) => l.selected)}
                indeterminate={
                  leftovers.some((l) => l.selected) && !leftovers.every((l) => l.selected)
                }
                onChange={(e) => {
                  const checked = e.currentTarget.checked;
                  setLeftovers((prev) => prev.map((l) => ({ ...l, selected: checked })));
                }}
              />
              <Text size="xs" c="dimmed" className="tabular-nums">
                Total:{" "}
                {formatBytes(
                  leftovers
                    .filter((l) => l.selected)
                    .reduce((acc, l) => acc + l.sizeBytes, 0)
                )}
              </Text>
            </Group>
          )}

          <ScrollArea h="calc(100vh - 280px)" mih={240}>
            <Stack gap="xs" pr="xs">
              {leftovers.map((item) => (
                <Paper
                  key={item.id}
                  withBorder
                  p="sm"
                  bg={item.selected ? "var(--mantine-color-red-light)" : undefined}
                  style={{
                    borderColor: item.selected
                      ? "var(--mantine-color-red-7)"
                      : undefined,
                  }}
                >
                  <Group align="flex-start" justify="space-between" wrap="nowrap" gap="sm">
                    <Checkbox
                      mt={2}
                      checked={item.selected}
                      onChange={(e) => {
                        const checked = e.currentTarget.checked;
                        setLeftovers((prev) =>
                          prev.map((l) =>
                            l.id === item.id ? { ...l, selected: checked } : l
                          )
                        );
                      }}
                    />
                    <div style={{ flex: 1, minWidth: 0 }}>
                      <Group gap={6} mb={4} wrap="wrap">
                        <Badge
                          size="xs"
                          color={item.kind === "RegistryKey" ? "grape" : "orange"}
                        >
                          {item.kind}
                        </Badge>
                        <Badge size="xs" variant="outline" color="gray">
                          {item.programName}
                        </Badge>
                        {item.sizeBytes > 0 && (
                          <Text size="xs" fw={700} className="tabular-nums">
                            {formatBytes(item.sizeBytes)}
                          </Text>
                        )}
                      </Group>
                      <Text
                        size="xs"
                        ff="monospace"
                        c="dimmed"
                        style={{ wordBreak: "break-all", lineHeight: 1.45 }}
                      >
                        {item.path}
                      </Text>
                    </div>
                    {item.kind !== "RegistryKey" && (
                      <Tooltip label="Open in Explorer">
                        <ActionIcon
                          size="sm"
                          variant="subtle"
                          color="gray"
                          onClick={() => openPathInExplorer(item.path)}
                        >
                          <IconFolderOpen size={15} />
                        </ActionIcon>
                      </Tooltip>
                    )}
                  </Group>
                </Paper>
              ))}
              {leftovers.length === 0 && (
                <Paper withBorder p="xl">
                  <Stack align="center" gap="xs">
                    <ThemeIcon color="teal" variant="light" size="lg">
                      <IconCheck size={18} />
                    </ThemeIcon>
                    <Text size="sm" c="dimmed" ta="center">
                      No leftover files or registry entries found.
                    </Text>
                  </Stack>
                </Paper>
              )}
            </Stack>
          </ScrollArea>

          <Group justify="flex-end">
            <Button variant="subtle" onClick={() => setLeftoverDrawerOpen(false)}>
              Close
            </Button>
            <Button
              color="red"
              leftSection={<IconTrash size={16} />}
              loading={isCleaningLeftovers}
              disabled={leftovers.filter((l) => l.selected).length === 0}
              onClick={confirmShredLeftovers}
            >
              Shred Selected Leftovers ({leftovers.filter((l) => l.selected).length})
            </Button>
          </Group>
        </Stack>
      </Drawer>

      {/* System Restore Points Drawer */}
      <Drawer
        opened={rpDrawerOpen}
        onClose={() => setRpDrawerOpen(false)}
        title="Windows System Restore Points"
        position="right"
        size="lg"
      >
        <Stack gap="md">
          <Paper withBorder p="sm">
            <Group gap="xs">
              <TextInput
                placeholder="Restore point description (optional)..."
                value={customRpDesc}
                onChange={(e) => setCustomRpDesc(e.currentTarget.value)}
                style={{ flex: 1 }}
                size="xs"
              />
              <Button
                size="xs"
                color="teal"
                leftSection={<IconShieldCheck size={14} />}
                loading={isCreatingRestore}
                onClick={async () => {
                  const ok = await handleCreateRestorePoint(customRpDesc);
                  if (ok) setCustomRpDesc("");
                }}
              >
                Create New
              </Button>
              <ActionIcon
                size="md"
                variant="default"
                loading={loadingRestorePoints}
                onClick={handleLoadRestorePoints}
                aria-label="Refresh restore points"
              >
                <IconRefresh size={15} />
              </ActionIcon>
            </Group>
          </Paper>

          <Divider label={`Available Restore Points (${restorePoints.length})`} />

          <ScrollArea h="calc(100vh - 240px)" mih={240}>
            <Stack gap="xs">
              {restorePoints.map((rp) => (
                <Paper key={rp.sequenceNumber} withBorder p="sm">
                  <Group justify="space-between" wrap="nowrap">
                    <div style={{ minWidth: 0 }}>
                      <Group gap={6} mb={4}>
                        <Badge size="xs" color="teal" variant="light">
                          #{rp.sequenceNumber}
                        </Badge>
                        <Badge size="xs" color="indigo" variant="outline">
                          {rp.restorePointType}
                        </Badge>
                        <Text size="xs" c="dimmed" className="tabular-nums">
                          {rp.creationTime}
                        </Text>
                      </Group>
                      <Text size="sm" fw={600} truncate>
                        {rp.description}
                      </Text>
                    </div>
                    <Button
                      size="xs"
                      variant="light"
                      color="orange"
                      onClick={() => confirmTriggerRestore(rp)}
                    >
                      Restore
                    </Button>
                  </Group>
                </Paper>
              ))}
              {!loadingRestorePoints && restorePoints.length === 0 && (
                <Paper withBorder p="xl">
                  <Text size="sm" c="dimmed" ta="center">
                    No restore points found (or System Protection is disabled on C:).
                    Click &quot;Create New&quot; above to create one.
                  </Text>
                </Paper>
              )}
            </Stack>
          </ScrollArea>
        </Stack>
      </Drawer>
    </Stack>
  );
}
