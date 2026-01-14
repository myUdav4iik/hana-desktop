export const platformState = $state({
  value: "" as string,
  set(platform: string) {
    this.value = platform;
  },
});

export const createVaultDialogState = $state({
  value: false,
  set(_value: boolean) {
    this.value = _value;
  }
});

export const sideMenuPinnedState = $state({
  value: false,
  set(_value: boolean) {
    this.value = _value;
  }
});

export const isResizingState = $state({
  value: false,
  set(_value: boolean) {
    this.value = _value;
  }
});

export const addHostDialogState = $state({
  value: false,
  set(_value: boolean) {
    this.value = _value;
  }
});