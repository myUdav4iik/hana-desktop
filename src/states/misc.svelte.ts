export const platformState = $state({
  value: "" as string,
  set(platform: string) {
    this.value = platform;
  },
});
