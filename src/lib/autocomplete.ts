// Terminal autocomplete service
// Uses @withfig/autocomplete for comprehensive command completion

import type { Terminal } from "@xterm/xterm";
// @ts-ignore - Dynamic import from @withfig/autocomplete
import figCompletions from "@withfig/autocomplete";
// @ts-ignore - Dynamic loader map
import figDynamic from "@withfig/autocomplete/dynamic";

// ============================================
// Fig Spec Types (from @withfig/autocomplete)
// ============================================

interface FigArg {
  name?: string;
  description?: string;
  isOptional?: boolean;
  isVariadic?: boolean;
  isCommand?: boolean;  // True if this arg expects a command (for sudo, env, etc.)
  template?: string | string[];
  generators?: unknown;
  suggestions?: (string | FigSuggestion)[];
}

interface FigOption {
  name: string | string[];
  description?: string;
  args?: FigArg | FigArg[];
  isRequired?: boolean;
  isPersistent?: boolean;
  exclusiveOn?: string[];
  dependsOn?: string[];
}

interface FigSuggestion {
  name: string;
  description?: string;
  icon?: string;
  type?: string;
}

interface FigSubcommand {
  name: string | string[];
  description?: string;
  subcommands?: FigSubcommand[];
  options?: FigOption[];
  args?: FigArg | FigArg[];
}

interface FigSpec {
  name: string | string[];
  description?: string;
  subcommands?: FigSubcommand[];
  options?: FigOption[];
  args?: FigArg | FigArg[];
}

export interface Suggestion {
  name: string;
  description?: string;
  type: 'command' | 'subcommand' | 'option' | 'special';
}

// ============================================
// Fig Spec Cache & Loader
// ============================================

// Available commands from @withfig/autocomplete
const availableCommands: Set<string> = new Set(figCompletions);

// Dynamic loaders from @withfig/autocomplete/dynamic
const figLoaders: Record<string, () => Promise<{ default: FigSpec }>> = figDynamic;

// Cache for loaded specs
const specCache: Map<string, FigSpec | null> = new Map();

// Dynamically load a command spec using the fig dynamic loader
async function loadSpec(command: string): Promise<FigSpec | null> {
  // Check cache first
  if (specCache.has(command)) {
    return specCache.get(command) || null;
  }

  // Check if command exists and has a loader
  const loader = figLoaders[command];
  if (!loader) {
    specCache.set(command, null);
    return null;
  }

  try {
    const module = await loader();
    const spec = module.default as FigSpec;
    specCache.set(command, spec);
    return spec;
  } catch {
    specCache.set(command, null);
    return null;
  }
}

// Aggressively preload common commands for instant completions
const preloadCommands = [
  // Core dev tools
  'git', 'docker', 'npm', 'pnpm', 'yarn', 'node', 'deno', 'bun',
  'python', 'python3', 'pip', 'pip3', 'cargo', 'go', 'rustc',
  // Package managers
  'apt', 'apt-get', 'brew', 'dnf', 'yum', 'pacman', 'snap', 'flatpak',
  'winget', 'choco', 'scoop',
  // Cloud & infra
  'kubectl', 'helm', 'terraform', 'aws', 'gcloud', 'az', 'ansible',
  // Passthrough/wrapper commands (have isCommand: true in args)
  'sudo', 'env', 'time', 'nice', 'nohup', 'watch', 'xargs', 'timeout',
  'doas', 'pkexec', 'strace', 'ltrace', 'gdb', 'lldb',
  // Common utilities
  'ssh', 'scp', 'rsync', 'curl', 'wget', 'tar', 'grep', 'find',
  'systemctl', 'journalctl', 'make', 'cmake',
];

// Preload all in parallel
Promise.all(
  preloadCommands
    .filter(cmd => figLoaders[cmd])
    .map(cmd => loadSpec(cmd).catch(() => null))
);

// ============================================
// Fallback Commands (for when Fig spec unavailable)
// ============================================

// Base commands - comprehensive list
const baseCommands: Suggestion[] = [
  // File operations
  { name: 'ls', description: 'List files', type: 'command' },
  { name: 'cd', description: 'Change dir', type: 'command' },
  { name: 'pwd', description: 'Print dir', type: 'command' },
  { name: 'mkdir', description: 'Create dir', type: 'command' },
  { name: 'rmdir', description: 'Remove dir', type: 'command' },
  { name: 'rm', description: 'Remove files', type: 'command' },
  { name: 'cp', description: 'Copy files', type: 'command' },
  { name: 'mv', description: 'Move files', type: 'command' },
  { name: 'touch', description: 'Create file', type: 'command' },
  { name: 'cat', description: 'Show file', type: 'command' },
  { name: 'head', description: 'First lines', type: 'command' },
  { name: 'tail', description: 'Last lines', type: 'command' },
  { name: 'less', description: 'View file', type: 'command' },
  { name: 'more', description: 'Page file', type: 'command' },
  { name: 'ln', description: 'Link files', type: 'command' },
  { name: 'readlink', description: 'Read link', type: 'command' },
  { name: 'file', description: 'File type', type: 'command' },
  { name: 'stat', description: 'File info', type: 'command' },
  
  // Search & filter
  { name: 'grep', description: 'Search text', type: 'command' },
  { name: 'egrep', description: 'Extended grep', type: 'command' },
  { name: 'fgrep', description: 'Fixed grep', type: 'command' },
  { name: 'find', description: 'Find files', type: 'command' },
  { name: 'locate', description: 'Fast find', type: 'command' },
  { name: 'which', description: 'Find cmd', type: 'command' },
  { name: 'whereis', description: 'Find binary', type: 'command' },
  { name: 'ag', description: 'Silver search', type: 'command' },
  { name: 'rg', description: 'Ripgrep', type: 'command' },
  { name: 'fd', description: 'Fast find', type: 'command' },
  { name: 'awk', description: 'Text process', type: 'command' },
  { name: 'sed', description: 'Stream edit', type: 'command' },
  { name: 'sort', description: 'Sort lines', type: 'command' },
  { name: 'uniq', description: 'Unique lines', type: 'command' },
  { name: 'wc', description: 'Word count', type: 'command' },
  { name: 'cut', description: 'Cut columns', type: 'command' },
  { name: 'tr', description: 'Translate', type: 'command' },
  { name: 'xargs', description: 'Build args', type: 'command' },
  
  // Process management
  { name: 'ps', description: 'Processes', type: 'command' },
  { name: 'top', description: 'Monitor', type: 'command' },
  { name: 'htop', description: 'Interactive top', type: 'command' },
  { name: 'kill', description: 'Kill proc', type: 'command' },
  { name: 'killall', description: 'Kill by name', type: 'command' },
  { name: 'pkill', description: 'Kill pattern', type: 'command' },
  { name: 'pgrep', description: 'Find proc', type: 'command' },
  { name: 'jobs', description: 'List jobs', type: 'command' },
  { name: 'bg', description: 'Background', type: 'command' },
  { name: 'fg', description: 'Foreground', type: 'command' },
  { name: 'nohup', description: 'No hangup', type: 'command' },
  { name: 'screen', description: 'Terminal mux', type: 'command' },
  { name: 'tmux', description: 'Terminal mux', type: 'command' },
  
  // Disk & storage
  { name: 'df', description: 'Disk usage', type: 'command' },
  { name: 'du', description: 'Dir size', type: 'command' },
  { name: 'mount', description: 'Mount fs', type: 'command' },
  { name: 'umount', description: 'Unmount fs', type: 'command' },
  { name: 'lsblk', description: 'List blocks', type: 'command' },
  { name: 'fdisk', description: 'Disk util', type: 'command' },
  { name: 'mkfs', description: 'Make fs', type: 'command' },
  { name: 'fsck', description: 'Check fs', type: 'command' },
  
  // Network
  { name: 'ping', description: 'Test conn', type: 'command' },
  { name: 'curl', description: 'Transfer', type: 'command' },
  { name: 'wget', description: 'Download', type: 'command' },
  { name: 'ssh', description: 'SSH conn', type: 'command' },
  { name: 'scp', description: 'Secure copy', type: 'command' },
  { name: 'rsync', description: 'Sync files', type: 'command' },
  { name: 'sftp', description: 'SFTP client', type: 'command' },
  { name: 'ftp', description: 'FTP client', type: 'command' },
  { name: 'netstat', description: 'Net stats', type: 'command' },
  { name: 'ss', description: 'Socket stats', type: 'command' },
  { name: 'ip', description: 'IP config', type: 'command' },
  { name: 'ifconfig', description: 'Interface cfg', type: 'command' },
  { name: 'route', description: 'Routing', type: 'command' },
  { name: 'traceroute', description: 'Trace route', type: 'command' },
  { name: 'dig', description: 'DNS lookup', type: 'command' },
  { name: 'nslookup', description: 'DNS query', type: 'command' },
  { name: 'host', description: 'DNS info', type: 'command' },
  { name: 'hostname', description: 'Host name', type: 'command' },
  { name: 'nc', description: 'Netcat', type: 'command' },
  { name: 'telnet', description: 'Telnet', type: 'command' },
  { name: 'iptables', description: 'Firewall', type: 'command' },
  { name: 'nmap', description: 'Port scan', type: 'command' },
  { name: 'tcpdump', description: 'Packet dump', type: 'command' },
  
  // User & permissions
  { name: 'sudo', description: 'As root', type: 'command' },
  { name: 'su', description: 'Switch user', type: 'command' },
  { name: 'chmod', description: 'Change perms', type: 'command' },
  { name: 'chown', description: 'Change owner', type: 'command' },
  { name: 'chgrp', description: 'Change group', type: 'command' },
  { name: 'useradd', description: 'Add user', type: 'command' },
  { name: 'userdel', description: 'Delete user', type: 'command' },
  { name: 'usermod', description: 'Modify user', type: 'command' },
  { name: 'groupadd', description: 'Add group', type: 'command' },
  { name: 'passwd', description: 'Set password', type: 'command' },
  { name: 'id', description: 'User IDs', type: 'command' },
  { name: 'whoami', description: 'Current user', type: 'command' },
  { name: 'who', description: 'Logged users', type: 'command' },
  { name: 'w', description: 'Who + what', type: 'command' },
  { name: 'last', description: 'Login history', type: 'command' },
  
  // System info
  { name: 'uname', description: 'System info', type: 'command' },
  { name: 'uptime', description: 'Uptime', type: 'command' },
  { name: 'dmesg', description: 'Kernel msgs', type: 'command' },
  { name: 'free', description: 'Memory info', type: 'command' },
  { name: 'vmstat', description: 'VM stats', type: 'command' },
  { name: 'iostat', description: 'IO stats', type: 'command' },
  { name: 'lscpu', description: 'CPU info', type: 'command' },
  { name: 'lsusb', description: 'USB devices', type: 'command' },
  { name: 'lspci', description: 'PCI devices', type: 'command' },
  { name: 'env', description: 'Environment', type: 'command' },
  { name: 'printenv', description: 'Print env', type: 'command' },
  { name: 'export', description: 'Set env var', type: 'command' },
  { name: 'date', description: 'Date/time', type: 'command' },
  { name: 'cal', description: 'Calendar', type: 'command' },
  
  // Archive & compression
  { name: 'tar', description: 'Archive', type: 'command' },
  { name: 'gzip', description: 'Compress gz', type: 'command' },
  { name: 'gunzip', description: 'Decompress gz', type: 'command' },
  { name: 'bzip2', description: 'Compress bz2', type: 'command' },
  { name: 'bunzip2', description: 'Decompress bz2', type: 'command' },
  { name: 'xz', description: 'Compress xz', type: 'command' },
  { name: 'unxz', description: 'Decompress xz', type: 'command' },
  { name: 'zip', description: 'Create zip', type: 'command' },
  { name: 'unzip', description: 'Extract zip', type: 'command' },
  { name: '7z', description: '7-Zip', type: 'command' },
  
  // Editors
  { name: 'vim', description: 'Vim editor', type: 'command' },
  { name: 'vi', description: 'Vi editor', type: 'command' },
  { name: 'nano', description: 'Nano editor', type: 'command' },
  { name: 'emacs', description: 'Emacs editor', type: 'command' },
  { name: 'code', description: 'VS Code', type: 'command' },
  
  // Package managers
  { name: 'apt', description: 'Apt pkg mgr', type: 'command' },
  { name: 'apt-get', description: 'Apt get', type: 'command' },
  { name: 'apt-cache', description: 'Apt cache', type: 'command' },
  { name: 'dpkg', description: 'Dpkg mgr', type: 'command' },
  { name: 'yum', description: 'Yum pkg mgr', type: 'command' },
  { name: 'dnf', description: 'DNF pkg mgr', type: 'command' },
  { name: 'rpm', description: 'RPM mgr', type: 'command' },
  { name: 'pacman', description: 'Pacman mgr', type: 'command' },
  { name: 'brew', description: 'Homebrew', type: 'command' },
  { name: 'snap', description: 'Snap pkgs', type: 'command' },
  { name: 'flatpak', description: 'Flatpak', type: 'command' },
  
  // Development tools
  { name: 'git', description: 'Git VCS', type: 'command' },
  { name: 'docker', description: 'Docker', type: 'command' },
  { name: 'npm', description: 'Node pkgs', type: 'command' },
  { name: 'pnpm', description: 'Fast npm', type: 'command' },
  { name: 'yarn', description: 'Yarn pkgs', type: 'command' },
  { name: 'node', description: 'Node.js', type: 'command' },
  { name: 'deno', description: 'Deno', type: 'command' },
  { name: 'bun', description: 'Bun', type: 'command' },
  { name: 'python', description: 'Python', type: 'command' },
  { name: 'python3', description: 'Python 3', type: 'command' },
  { name: 'pip', description: 'Pip pkgs', type: 'command' },
  { name: 'pip3', description: 'Pip 3 pkgs', type: 'command' },
  { name: 'cargo', description: 'Rust pkgs', type: 'command' },
  { name: 'rustc', description: 'Rust compiler', type: 'command' },
  { name: 'go', description: 'Go lang', type: 'command' },
  { name: 'java', description: 'Java', type: 'command' },
  { name: 'javac', description: 'Java compiler', type: 'command' },
  { name: 'mvn', description: 'Maven', type: 'command' },
  { name: 'gradle', description: 'Gradle', type: 'command' },
  { name: 'make', description: 'Make build', type: 'command' },
  { name: 'cmake', description: 'CMake', type: 'command' },
  { name: 'gcc', description: 'GCC compiler', type: 'command' },
  { name: 'g++', description: 'G++ compiler', type: 'command' },
  { name: 'clang', description: 'Clang', type: 'command' },
  { name: 'gdb', description: 'GNU debugger', type: 'command' },
  { name: 'lldb', description: 'LLVM debugger', type: 'command' },
  { name: 'kubectl', description: 'Kubernetes', type: 'command' },
  { name: 'helm', description: 'Helm charts', type: 'command' },
  { name: 'terraform', description: 'Terraform', type: 'command' },
  { name: 'ansible', description: 'Ansible', type: 'command' },
  { name: 'aws', description: 'AWS CLI', type: 'command' },
  { name: 'gcloud', description: 'Google Cloud', type: 'command' },
  { name: 'az', description: 'Azure CLI', type: 'command' },
  
  // Misc
  { name: 'echo', description: 'Print text', type: 'command' },
  { name: 'printf', description: 'Format print', type: 'command' },
  { name: 'clear', description: 'Clear screen', type: 'command' },
  { name: 'reset', description: 'Reset term', type: 'command' },
  { name: 'exit', description: 'Exit shell', type: 'command' },
  { name: 'logout', description: 'Logout', type: 'command' },
  { name: 'history', description: 'Cmd history', type: 'command' },
  { name: 'alias', description: 'Set alias', type: 'command' },
  { name: 'unalias', description: 'Remove alias', type: 'command' },
  { name: 'man', description: 'Manual', type: 'command' },
  { name: 'info', description: 'Info pages', type: 'command' },
  { name: 'help', description: 'Help', type: 'command' },
  { name: 'apropos', description: 'Search man', type: 'command' },
  { name: 'sleep', description: 'Sleep', type: 'command' },
  { name: 'watch', description: 'Run repeat', type: 'command' },
  { name: 'time', description: 'Time cmd', type: 'command' },
  { name: 'timeout', description: 'Timeout cmd', type: 'command' },
  { name: 'tee', description: 'Tee output', type: 'command' },
  { name: 'yes', description: 'Repeat yes', type: 'command' },
  { name: 'true', description: 'Return true', type: 'command' },
  { name: 'false', description: 'Return false', type: 'command' },
  { name: 'test', description: 'Test cond', type: 'command' },
  { name: 'crontab', description: 'Cron jobs', type: 'command' },
  { name: 'at', description: 'Schedule cmd', type: 'command' },
  { name: 'systemctl', description: 'Systemd ctl', type: 'command' },
  { name: 'journalctl', description: 'Journal logs', type: 'command' },
  { name: 'service', description: 'Services', type: 'command' },
];

const windowsCommands: Suggestion[] = [
  // File & directory
  { name: 'dir', description: 'List files', type: 'command' },
  { name: 'cd', description: 'Change dir', type: 'command' },
  { name: 'md', description: 'Make dir', type: 'command' },
  { name: 'mkdir', description: 'Make dir', type: 'command' },
  { name: 'rd', description: 'Remove dir', type: 'command' },
  { name: 'rmdir', description: 'Remove dir', type: 'command' },
  { name: 'copy', description: 'Copy files', type: 'command' },
  { name: 'xcopy', description: 'Extended copy', type: 'command' },
  { name: 'robocopy', description: 'Robust copy', type: 'command' },
  { name: 'move', description: 'Move files', type: 'command' },
  { name: 'del', description: 'Delete files', type: 'command' },
  { name: 'erase', description: 'Erase files', type: 'command' },
  { name: 'ren', description: 'Rename', type: 'command' },
  { name: 'rename', description: 'Rename', type: 'command' },
  { name: 'type', description: 'Show file', type: 'command' },
  { name: 'more', description: 'Page output', type: 'command' },
  { name: 'attrib', description: 'Attributes', type: 'command' },
  { name: 'tree', description: 'Dir tree', type: 'command' },
  { name: 'comp', description: 'Compare', type: 'command' },
  { name: 'fc', description: 'File compare', type: 'command' },
  { name: 'find', description: 'Find string', type: 'command' },
  { name: 'findstr', description: 'Find regex', type: 'command' },
  { name: 'where', description: 'Find file', type: 'command' },
  { name: 'mklink', description: 'Make link', type: 'command' },
  
  // System info
  { name: 'systeminfo', description: 'Sys info', type: 'command' },
  { name: 'hostname', description: 'Host name', type: 'command' },
  { name: 'ver', description: 'Version', type: 'command' },
  { name: 'date', description: 'Date', type: 'command' },
  { name: 'time', description: 'Time', type: 'command' },
  { name: 'whoami', description: 'Current user', type: 'command' },
  { name: 'set', description: 'Env vars', type: 'command' },
  { name: 'setx', description: 'Set env var', type: 'command' },
  { name: 'path', description: 'Path var', type: 'command' },
  
  // Process management
  { name: 'tasklist', description: 'Processes', type: 'command' },
  { name: 'taskkill', description: 'Kill proc', type: 'command' },
  { name: 'start', description: 'Start app', type: 'command' },
  { name: 'wmic', description: 'WMI cmd', type: 'command' },
  { name: 'schtasks', description: 'Schedule', type: 'command' },
  
  // Network
  { name: 'ipconfig', description: 'IP config', type: 'command' },
  { name: 'ping', description: 'Ping host', type: 'command' },
  { name: 'tracert', description: 'Trace route', type: 'command' },
  { name: 'nslookup', description: 'DNS lookup', type: 'command' },
  { name: 'netstat', description: 'Net stats', type: 'command' },
  { name: 'netsh', description: 'Net shell', type: 'command' },
  { name: 'arp', description: 'ARP table', type: 'command' },
  { name: 'route', description: 'Routing', type: 'command' },
  { name: 'net', description: 'Net cmds', type: 'command' },
  { name: 'nbtstat', description: 'NetBIOS', type: 'command' },
  { name: 'ftp', description: 'FTP client', type: 'command' },
  { name: 'telnet', description: 'Telnet', type: 'command' },
  { name: 'curl', description: 'Transfer', type: 'command' },
  
  // Disk & storage
  { name: 'chkdsk', description: 'Check disk', type: 'command' },
  { name: 'diskpart', description: 'Disk mgmt', type: 'command' },
  { name: 'format', description: 'Format disk', type: 'command' },
  { name: 'label', description: 'Vol label', type: 'command' },
  { name: 'vol', description: 'Vol info', type: 'command' },
  { name: 'defrag', description: 'Defrag', type: 'command' },
  { name: 'fsutil', description: 'FS util', type: 'command' },
  
  // User & security
  { name: 'runas', description: 'Run as', type: 'command' },
  { name: 'icacls', description: 'Perms', type: 'command' },
  { name: 'cacls', description: 'ACLs', type: 'command' },
  { name: 'cipher', description: 'Encrypt', type: 'command' },
  { name: 'net user', description: 'User mgmt', type: 'command' },
  { name: 'net localgroup', description: 'Groups', type: 'command' },
  
  // Services
  { name: 'sc', description: 'Service ctl', type: 'command' },
  { name: 'services.msc', description: 'Services', type: 'command' },
  
  // Registry
  { name: 'reg', description: 'Registry', type: 'command' },
  { name: 'regedit', description: 'Reg editor', type: 'command' },
  
  // PowerShell & shells
  { name: 'powershell', description: 'PowerShell', type: 'command' },
  { name: 'pwsh', description: 'PowerShell 7', type: 'command' },
  { name: 'cmd', description: 'CMD shell', type: 'command' },
  { name: 'wsl', description: 'WSL Linux', type: 'command' },
  { name: 'bash', description: 'Bash (WSL)', type: 'command' },
  
  // Package managers
  { name: 'winget', description: 'Windows pkgs', type: 'command' },
  { name: 'choco', description: 'Chocolatey', type: 'command' },
  { name: 'scoop', description: 'Scoop pkgs', type: 'command' },
  
  // Development
  { name: 'code', description: 'VS Code', type: 'command' },
  { name: 'git', description: 'Git VCS', type: 'command' },
  { name: 'docker', description: 'Docker', type: 'command' },
  { name: 'npm', description: 'Node pkgs', type: 'command' },
  { name: 'pnpm', description: 'Fast npm', type: 'command' },
  { name: 'yarn', description: 'Yarn pkgs', type: 'command' },
  { name: 'node', description: 'Node.js', type: 'command' },
  { name: 'python', description: 'Python', type: 'command' },
  { name: 'pip', description: 'Pip pkgs', type: 'command' },
  
  // Misc
  { name: 'cls', description: 'Clear', type: 'command' },
  { name: 'exit', description: 'Exit', type: 'command' },
  { name: 'echo', description: 'Print', type: 'command' },
  { name: 'pause', description: 'Pause', type: 'command' },
  { name: 'help', description: 'Help', type: 'command' },
  { name: 'clip', description: 'Clipboard', type: 'command' },
  { name: 'shutdown', description: 'Shutdown', type: 'command' },
  { name: 'logoff', description: 'Log off', type: 'command' },
  { name: 'notepad', description: 'Notepad', type: 'command' },
  { name: 'mstsc', description: 'RDP', type: 'command' },
  { name: 'control', description: 'Control panel', type: 'command' },
  { name: 'msconfig', description: 'Sys config', type: 'command' },
  { name: 'dxdiag', description: 'DirectX', type: 'command' },
  { name: 'devmgmt.msc', description: 'Devices', type: 'command' },
  { name: 'compmgmt.msc', description: 'Comp mgmt', type: 'command' },
  { name: 'eventvwr.msc', description: 'Events', type: 'command' },
];

// ============================================
// Autocomplete Class
// ============================================

const MAX_SUGGESTIONS = 6;

export interface AutocompleteState {
  isVisible: boolean;
  suggestions: Suggestion[];
  selectedIndex: number;
  inputBuffer: string;
}

export class TerminalAutocomplete {
  private terminal: Terminal;
  private state: AutocompleteState;
  private overlayElement: HTMLDivElement | null = null;
  private isWindows: boolean;
  private enabled: boolean = true;

  constructor(terminal: Terminal, containerElement: HTMLElement, isWindows: boolean = false) {
    this.terminal = terminal;
    this.isWindows = isWindows;
    this.state = {
      isVisible: false,
      suggestions: [],
      selectedIndex: 0,
      inputBuffer: '',
    };

    this.createOverlay(containerElement);
  }

  private createOverlay(container: HTMLElement) {
    this.overlayElement = document.createElement('div');
    this.overlayElement.className = 'ac';
    this.overlayElement.innerHTML = `
      <style>
        .ac {
          position: absolute;
          z-index: 100;
          display: none;
          min-width: 140px;
          max-width: 200px;
          background: hsl(0 0% 8%);
          border: 1px solid hsl(0 0% 18%);
          border-radius: 4px;
          font-family: 'JetBrains Mono', monospace;
          font-size: 11px;
          overflow: hidden;
        }
        .ac.visible { display: block; }
        .ac-item {
          display: flex;
          align-items: center;
          justify-content: space-between;
          gap: 6px;
          padding: 3px 6px;
          cursor: pointer;
        }
        .ac-item:hover, .ac-item.sel {
          background: hsl(0 0% 14%);
        }
        .ac-item.hana { background: hsl(217 50% 15% / 0.5); }
        .ac-item.hana.sel { background: hsl(217 50% 20% / 0.6); }
        .ac-name { color: hsl(0 0% 85%); }
        .ac-name.hana { color: hsl(217 80% 70%); }
        .ac-desc {
          color: hsl(0 0% 40%);
          font-size: 10px;
          white-space: nowrap;
          overflow: hidden;
          text-overflow: ellipsis;
          max-width: 80px;
        }
      </style>
      <div class="ac-list"></div>
    `;
    container.style.position = 'relative';
    container.appendChild(this.overlayElement);
  }

  setEnabled(enabled: boolean) {
    this.enabled = enabled;
    if (!enabled) this.hide();
  }

  updateBuffer(buffer: string) {
    if (!this.enabled) return;

    this.state.inputBuffer = buffer;
    const trimmed = buffer.trimStart();
    
    if (trimmed.length === 0) {
      this.hide();
      return;
    }

    // Check if we're at a password prompt - don't show autocomplete
    const currentLine = this.getCurrentLine();
    if (this.isPasswordPrompt(currentLine)) {
      this.hide();
      return;
    }

    // Use async getSuggestions
    this.getSuggestionsAsync(trimmed).then(suggestions => {
      if (suggestions.length === 0) {
        this.hide();
        return;
      }

      this.state.suggestions = suggestions;
      this.state.selectedIndex = 0;
      this.updatePosition();
      this.render();
      this.show();
    });
  }

  // Get the current line from terminal buffer
  private getCurrentLine(): string {
    const buffer = this.terminal.buffer.active;
    const line = buffer.getLine(buffer.cursorY);
    return line?.translateToString(true) || '';
  }

  // Check if current line looks like a password prompt
  private isPasswordPrompt(line: string): boolean {
    const lower = line.toLowerCase();
    return (
      lower.includes('password') ||
      lower.includes('passphrase') ||
      lower.includes('[sudo]') ||
      lower.includes('enter pin') ||
      lower.includes('authentication') ||
      lower.endsWith(':') && (lower.includes('key') || lower.includes('token'))
    );
  }

  private async getSuggestionsAsync(input: string): Promise<Suggestion[]> {
    const parts = input.split(/\s+/);
    const result: Suggestion[] = [];
    
    // Check for @hana pattern first
    if (input.startsWith('@') || input.toLowerCase().startsWith('@h')) {
      if ('@hana'.startsWith(input.toLowerCase())) {
        result.push({ name: '@hana', description: 'Ask AI', type: 'special' });
      }
    }

    // If just one part, we're typing a command
    if (parts.length === 1) {
      return [...result, ...await this.getCommandSuggestions(parts[0])];
    }

    // Skip autocomplete for sudo until user starts typing the command
    // e.g., "sudo " shows nothing, but "sudo g" shows git, grep, etc.
    const lastPart = parts[parts.length - 1];
    if (parts[0].toLowerCase() === 'sudo' && parts.length === 2 && lastPart === '') {
      return result;
    }

    // Multi-part input: traverse Fig spec tree
    const suggestions = await this.traverseSpecTree(parts);
    return [...result, ...suggestions].slice(0, MAX_SUGGESTIONS);
  }

  // Get command completions (for first word or after isCommand args)
  private async getCommandSuggestions(prefix: string): Promise<Suggestion[]> {
    const lowerPrefix = prefix.toLowerCase();
    const suggestions: Suggestion[] = [];

    // Fig commands first (cross-platform)
    for (const cmd of availableCommands) {
      if (cmd.toLowerCase().startsWith(lowerPrefix) && !cmd.includes('/')) {
        suggestions.push({ name: cmd, description: 'Command', type: 'command' });
        if (suggestions.length >= MAX_SUGGESTIONS) break;
      }
    }

    // Add platform-specific fallback commands
    // Windows terminal: Windows commands only (no Unix)
    // Linux/SSH terminal: Linux/Unix commands only (no Windows)
    const fallbackCommands = this.isWindows ? windowsCommands : baseCommands;
    
    for (const cmd of fallbackCommands) {
      if (cmd.name.toLowerCase().startsWith(lowerPrefix) && 
          !suggestions.some(s => s.name === cmd.name)) {
        suggestions.push(cmd);
        if (suggestions.length >= MAX_SUGGESTIONS) break;
      }
    }

    return suggestions.slice(0, MAX_SUGGESTIONS);
  }

  // Traverse the spec tree following isCommand args when needed
  private async traverseSpecTree(parts: string[]): Promise<Suggestion[]> {
    let partIndex = 0;
    let currentSpec: FigSpec | FigSubcommand | null = null;
    let currentContext: { subcommands?: FigSubcommand[], options?: FigOption[], args?: FigArg | FigArg[] } | null = null;

    // Load initial command spec
    const baseCommand = parts[0].toLowerCase();
    currentSpec = await loadSpec(baseCommand);
    
    if (!currentSpec) {
      // No spec, can't provide suggestions
      return [];
    }

    currentContext = currentSpec;
    partIndex = 1;

    // Track position in args array for commands with multiple positional args
    let argPosition = 0;

    // Traverse through completed parts (all except the last one we're typing)
    while (partIndex < parts.length - 1) {
      const currentPart = parts[partIndex];
      
      // Skip empty parts
      if (!currentPart) {
        partIndex++;
        continue;
      }

      // Check if current part is an option
      if (currentPart.startsWith('-') && currentContext?.options) {
        const opt = this.findOption(currentContext.options, currentPart);
        if (opt?.args) {
          // Option takes args, skip them
          const optArgs = Array.isArray(opt.args) ? opt.args : [opt.args];
          partIndex++; // Skip the option itself
          // Skip argument values for this option
          for (const arg of optArgs) {
            if (partIndex < parts.length - 1 && !parts[partIndex].startsWith('-')) {
              partIndex++;
            }
            if (!arg.isVariadic) break;
          }
          continue;
        }
        partIndex++;
        continue;
      }

      // Check if current part matches a subcommand
      if (currentContext?.subcommands) {
        const sub = this.findSubcommand(currentContext.subcommands, currentPart);
        if (sub) {
          currentContext = sub;
          argPosition = 0; // Reset arg position for new subcommand
          partIndex++;
          continue;
        }
      }

      // Check if we're at an arg position with isCommand: true
      const args = currentContext?.args;
      const argsArray = args ? (Array.isArray(args) ? args : [args]) : [];
      const currentArg = argsArray[Math.min(argPosition, argsArray.length - 1)];
      
      if (currentArg && (currentArg as any).isCommand) {
        // This arg expects a command! Load that command's spec and continue
        const nestedCommand = currentPart.toLowerCase();
        const nestedSpec = await loadSpec(nestedCommand);
        
        if (nestedSpec) {
          currentSpec = nestedSpec;
          currentContext = nestedSpec;
          argPosition = 0;
          partIndex++;
          continue;
        }
      }

      // Regular arg, advance position
      if (currentArg?.isVariadic) {
        // Variadic consumes everything, stay at this position
      } else {
        argPosition++;
      }
      partIndex++;
    }

    // Now generate suggestions for the last (incomplete) part
    const currentWord = parts[parts.length - 1] || '';
    const lowerWord = currentWord.toLowerCase();
    const suggestions: Suggestion[] = [];

    // Check if we should show commands (isCommand: true on current arg)
    const args = currentContext?.args;
    const argsArray = args ? (Array.isArray(args) ? args : [args]) : [];
    const currentArg = argsArray[Math.min(argPosition, argsArray.length - 1)];
    
    if (currentArg && (currentArg as any).isCommand) {
      // Show command suggestions!
      return this.getCommandSuggestions(currentWord);
    }

    // Show subcommands if available
    if (currentContext?.subcommands) {
      for (const sub of currentContext.subcommands) {
        const names = Array.isArray(sub.name) ? sub.name : [sub.name];
        if (names.some((n: string) => n.toLowerCase().startsWith(lowerWord))) {
          suggestions.push({
            name: names[0],
            description: sub.description || '',
            type: 'subcommand',
          });
        }
        if (suggestions.length >= MAX_SUGGESTIONS) break;
      }
    }

    // Show options if typing starts with -
    if (currentWord.startsWith('-') && currentContext?.options) {
      for (const opt of currentContext.options) {
        const names = Array.isArray(opt.name) ? opt.name : [opt.name];
        if (names.some((n: string) => n.toLowerCase().startsWith(lowerWord))) {
          suggestions.push({
            name: names[0],
            description: opt.description || '',
            type: 'option',
          });
        }
        if (suggestions.length >= MAX_SUGGESTIONS) break;
      }
    }

    // Show arg suggestions if available
    if (currentArg?.suggestions && !currentWord.startsWith('-')) {
      for (const sug of currentArg.suggestions) {
        const name = typeof sug === 'string' ? sug : sug.name;
        const desc = typeof sug === 'string' ? '' : (sug.description || '');
        if (name.toLowerCase().startsWith(lowerWord)) {
          suggestions.push({ name, description: desc, type: 'subcommand' });
        }
        if (suggestions.length >= MAX_SUGGESTIONS) break;
      }
    }

    return suggestions.slice(0, MAX_SUGGESTIONS);
  }

  private findSubcommand(subcommands: FigSubcommand[], name: string): FigSubcommand | null {
    const lowerName = name.toLowerCase();
    for (const sub of subcommands) {
      const names = Array.isArray(sub.name) ? sub.name : [sub.name];
      if (names.some((n: string) => n.toLowerCase() === lowerName)) {
        return sub;
      }
    }
    return null;
  }

  private findOption(options: FigOption[], name: string): FigOption | null {
    const lowerName = name.toLowerCase();
    for (const opt of options) {
      const names = Array.isArray(opt.name) ? opt.name : [opt.name];
      if (names.some((n: string) => n.toLowerCase() === lowerName)) {
        return opt;
      }
    }
    return null;
  }

  private updatePosition() {
    // Get terminal dimensions for proper positioning
    const cellHeight = 17; // Approximate cell height in pixels
    const cellWidth = 8.4; // Approximate cell width in pixels
    const cursorY = (this.terminal.buffer.active.cursorY + 1) * cellHeight;
    const cursorX = this.terminal.buffer.active.cursorX * cellWidth;
    
    if (this.overlayElement) {
      const container = this.overlayElement.parentElement;
      const containerHeight = container?.clientHeight || 400;
      const dropdownHeight = Math.min(this.state.suggestions.length, MAX_SUGGESTIONS) * 24 + 8; // approx item height + padding
      
      // Check if dropdown would overflow bottom
      const wouldOverflow = cursorY + dropdownHeight + 16 > containerHeight;
      
      this.overlayElement.style.left = `${Math.max(4, cursorX - 4)}px`;
      
      if (wouldOverflow) {
        // Position above the cursor
        const cursorTopY = this.terminal.buffer.active.cursorY * cellHeight;
        this.overlayElement.style.top = '';
        this.overlayElement.style.bottom = `${containerHeight - cursorTopY + 4}px`;
      } else {
        // Position below the cursor (default)
        this.overlayElement.style.bottom = '';
        this.overlayElement.style.top = `${cursorY + 8}px`;
      }
    }
  }

  private render() {
    if (!this.overlayElement) return;

    const itemsContainer = this.overlayElement.querySelector('.ac-list');
    if (!itemsContainer) return;

    itemsContainer.innerHTML = this.state.suggestions
      .map((suggestion, index) => {
        const isSelected = index === this.state.selectedIndex;
        const isHana = suggestion.type === 'special';
        
        return `
          <div class="ac-item ${isSelected ? 'sel' : ''} ${isHana ? 'hana' : ''}" data-index="${index}">
            <span class="ac-name ${isHana ? 'hana' : ''}">${suggestion.name}</span>
            ${suggestion.description ? `<span class="ac-desc">${suggestion.description}</span>` : ''}
          </div>
        `;
      })
      .join('');

    // Click handlers
    itemsContainer.querySelectorAll('.ac-item').forEach((item) => {
      item.addEventListener('click', () => {
        const index = parseInt((item as HTMLElement).dataset.index || '0');
        this.state.selectedIndex = index;
        this.accept();
      });
    });
  }

  show() {
    if (this.overlayElement) {
      this.overlayElement.classList.add('visible');
      this.state.isVisible = true;
    }
  }

  hide() {
    if (this.overlayElement) {
      this.overlayElement.classList.remove('visible');
      this.state.isVisible = false;
    }
  }

  isVisible(): boolean {
    return this.state.isVisible;
  }

  moveSelection(direction: 'up' | 'down') {
    if (!this.state.isVisible || this.state.suggestions.length === 0) return;

    if (direction === 'up') {
      this.state.selectedIndex = Math.max(0, this.state.selectedIndex - 1);
    } else {
      this.state.selectedIndex = Math.min(
        this.state.suggestions.length - 1,
        this.state.selectedIndex + 1
      );
    }

    this.render();
  }

  accept(): string | null {
    if (!this.state.isVisible || this.state.suggestions.length === 0) {
      return null;
    }

    const selected = this.state.suggestions[this.state.selectedIndex];
    if (!selected) return null;

    const parts = this.state.inputBuffer.trimStart().split(/\s+/);
    const currentWord = parts[parts.length - 1] || '';
    const completion = selected.name.slice(currentWord.length);
    
    this.hide();
    return completion;
  }

  getSelectedSuggestion(): Suggestion | null {
    if (!this.state.isVisible || this.state.suggestions.length === 0) {
      return null;
    }
    return this.state.suggestions[this.state.selectedIndex] || null;
  }

  destroy() {
    if (this.overlayElement && this.overlayElement.parentNode) {
      this.overlayElement.parentNode.removeChild(this.overlayElement);
    }
    this.overlayElement = null;
  }
}
