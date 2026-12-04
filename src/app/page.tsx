"use client";

import React, { useEffect, useState } from "react";
import {
  ActionIcon,
  AppShell,
  Badge,
  Container,
  Divider,
  Group,
  ScrollArea,
  Tabs,
  Text,
  ThemeIcon,
  Title,
  Tooltip,
  useComputedColorScheme,
  useMantineColorScheme,
} from "@mantine/core";
import {
  IconApps,
  IconCopy,
  IconMinus,
  IconMoon,
  IconPackage,
  IconShieldCheck,
  IconSquare,
  IconSun,
  IconX,
} from "@tabler/icons-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import InstalledAppsTab from "@/components/InstalledAppsTab";
import AppHubTab from "@/components/AppHubTab";
import { isTauriRuntime } from "@/lib/tauri";

export default function HomePage() {
  const [activeTab, setActiveTab] = useState<string | null>("installed");
  const [isMaximized, setIsMaximized] = useState(false);
  const { setColorScheme } = useMantineColorScheme();
  const computedColorScheme = useComputedColorScheme("dark", {
    getInitialValueInEffect: true,
  });

  useEffect(() => {
    if (!isTauriRuntime()) return;
    const win = getCurrentWindow();
    win.isMaximized().then(setIsMaximized).catch(() => {});
    let unlisten: (() => void) | undefined;
    win
      .onResized(() => {
        win.isMaximized().then(setIsMaximized).catch(() => {});
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const toggleTheme = () => {
    setColorScheme(computedColorScheme === "dark" ? "light" : "dark");
  };

  const handleMinimize = async () => {
    if (!isTauriRuntime()) return;
    await getCurrentWindow().minimize();
  };

  const handleToggleMaximize = async () => {
    if (!isTauriRuntime()) return;
    const win = getCurrentWindow();
    await win.toggleMaximize();
    setIsMaximized(await win.isMaximized());
  };

  const handleClose = async () => {
    if (!isTauriRuntime()) return;
    await getCurrentWindow().close();
  };

  return (
    <AppShell header={{ height: 64 }} padding={0}>
      <AppShell.Header data-tauri-drag-region px="md">
        <Group h="100%" justify="space-between" wrap="nowrap" data-tauri-drag-region>
          <Group gap="sm" wrap="nowrap" data-tauri-drag-region>
            <ThemeIcon
              size={38}
              radius="md"
              variant="gradient"
              gradient={{ from: "indigo", to: "cyan", deg: 135 }}
              style={{ pointerEvents: "none" }}
            >
              <IconShieldCheck size={20} />
            </ThemeIcon>
            <div data-tauri-drag-region style={{ userSelect: "none" }}>
              <Group gap={8} align="center" data-tauri-drag-region>
                <Title order={4} lh={1.1} fw={800} data-tauri-drag-region>
                  App Manager
                </Title>
                <Badge size="xs" variant="light" color="indigo">
                  v0.1
                </Badge>
              </Group>
              <Text size="xs" c="dimmed" data-tauri-drag-region>
                alsasoft
              </Text>
            </div>
          </Group>

          <Group gap="xs" wrap="nowrap">
            <Tabs value={activeTab} onChange={setActiveTab} variant="pills">
              <Tabs.List>
                <Tabs.Tab value="installed" leftSection={<IconApps size={15} />}>
                  PC Programs & Uninstaller
                </Tabs.Tab>
                <Tabs.Tab value="hub" leftSection={<IconPackage size={15} />}>
                  App Hub & Bundle Creator
                </Tabs.Tab>
              </Tabs.List>
            </Tabs>

            <Tooltip
              label={
                computedColorScheme === "dark"
                  ? "Switch to Light theme"
                  : "Switch to Dark theme"
              }
            >
              <ActionIcon
                variant="default"
                size="lg"
                radius="md"
                onClick={toggleTheme}
                aria-label="Toggle color scheme"
              >
                {computedColorScheme === "dark" ? (
                  <IconSun size={17} />
                ) : (
                  <IconMoon size={17} />
                )}
              </ActionIcon>
            </Tooltip>

            <Divider orientation="vertical" mx={2} h={24} my="auto" />

            {/* Custom Window Controls */}
            <Group gap={4} wrap="nowrap">
              <Tooltip label="Minimize">
                <ActionIcon
                  variant="subtle"
                  color="gray"
                  size="lg"
                  radius="md"
                  onClick={handleMinimize}
                  aria-label="Minimize window"
                >
                  <IconMinus size={16} />
                </ActionIcon>
              </Tooltip>

              <Tooltip label={isMaximized ? "Restore" : "Maximize"}>
                <ActionIcon
                  variant="subtle"
                  color="gray"
                  size="lg"
                  radius="md"
                  onClick={handleToggleMaximize}
                  aria-label={isMaximized ? "Restore window" : "Maximize window"}
                >
                  {isMaximized ? <IconCopy size={14} /> : <IconSquare size={14} />}
                </ActionIcon>
              </Tooltip>

              <Tooltip label="Close">
                <ActionIcon
                  variant="subtle"
                  color="red"
                  size="lg"
                  radius="md"
                  onClick={handleClose}
                  aria-label="Close window"
                >
                  <IconX size={16} />
                </ActionIcon>
              </Tooltip>
            </Group>
          </Group>
        </Group>
      </AppShell.Header>

      <AppShell.Main>
        <ScrollArea h="calc(100vh - 64px)" scrollbarSize={8} type="hover">
          <Container size="xl" py="md">
            {activeTab === "installed" ? <InstalledAppsTab /> : <AppHubTab />}
          </Container>
        </ScrollArea>
      </AppShell.Main>
    </AppShell>
  );
}
