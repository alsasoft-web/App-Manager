import "@mantine/core/styles.css";
import "@mantine/notifications/styles.css";
import "@mantine/charts/styles.css";
import "./globals.css";

import type { Metadata } from "next";
import { Plus_Jakarta_Sans, JetBrains_Mono } from "next/font/google";
import {
  ColorSchemeScript,
  MantineProvider,
  createTheme,
} from "@mantine/core";
import { ModalsProvider } from "@mantine/modals";
import { Notifications } from "@mantine/notifications";

const jakarta = Plus_Jakarta_Sans({
  subsets: ["latin"],
  weight: ["400", "500", "600", "700", "800"],
  variable: "--font-jakarta",
});

const jetbrainsMono = JetBrains_Mono({
  subsets: ["latin"],
  weight: ["400", "500", "600"],
  variable: "--font-mono",
});

export const metadata: Metadata = {
  title: "App Manager — Deep Uninstaller & Fast Bundle Hub",
  description:
    "Scan installed and portable Windows apps, inspect AppData sizes, detect updates, batch uninstall with leftover & registry cleanup, and build multi-app installers.",
};

const theme = createTheme({
  primaryColor: "indigo",
  defaultRadius: "md",
  colors: {
    dark: [
      "#d5d7da",
      "#acaebf",
      "#8c8fa3",
      "#666980",
      "#2a2a32",
      "#1c1c22",
      "#111114",
      "#070708",
      "#0b0b0d",
      "#040405",
    ],
  },
  fontFamily: `var(--font-jakarta), -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif`,
  fontFamilyMonospace: `var(--font-mono), ui-monospace, SFMono-Regular, Menlo, monospace`,
  headings: {
    fontFamily: `var(--font-jakarta), -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif`,
    fontWeight: "700",
  },
  components: {
    Paper: {
      defaultProps: {
        radius: "md",
      },
    },
    Card: {
      defaultProps: {
        radius: "md",
      },
    },
    ScrollArea: {
      defaultProps: {
        scrollbarSize: 8,
        type: "hover",
      },
    },
  },
});

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html
      lang="en"
      className={`${jakarta.variable} ${jetbrainsMono.variable}`}
      suppressHydrationWarning
    >
      <head>
        <ColorSchemeScript defaultColorScheme="dark" />
      </head>
      <body>
        <MantineProvider theme={theme} defaultColorScheme="dark">
          <ModalsProvider>
            <Notifications position="bottom-right" zIndex={2000} />
            {children}
          </ModalsProvider>
        </MantineProvider>
      </body>
    </html>
  );
}
