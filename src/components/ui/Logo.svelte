<script lang="ts">
  let {
    foreground = "var(--foreground)",
    background = "rgba(0, 0, 0, 0)",
    class: className = "",
    raster = false,
  } = $props();
</script>

{#if raster}
  <img src="/Logo.png" alt="Hana Logo" class={`aspect-square ${className}`} />
{:else}
  <svg
    width="512"
    height="512"
    viewBox="0 0 512 512"
    fill="none"
    xmlns="http://www.w3.org/2000/svg"
    class={`aspect-square ${className}`}
  >
    <mask
      id="mask0_0_1"
      style="mask-type:alpha"
      maskUnits="userSpaceOnUse"
      x="101"
      y="321"
      width="180"
      height="90"
    >
      <rect x="101" y="321" width="180" height="90" fill="white" />
    </mask>
    <g mask="url(#mask0_0_1)">
      <circle
        cx="191"
        cy="321"
        r="65"
        stroke={foreground}
        stroke-width="50"
        stroke-miterlimit="16"
      />
    </g>
    <mask
      id="mask1_0_1"
      style="mask-type:alpha"
      maskUnits="userSpaceOnUse"
      x="231"
      y="101"
      width="180"
      height="90"
    >
      <rect
        x="411"
        y="191"
        width="180"
        height="90"
        transform="rotate(-180 411 191)"
        fill="white"
      />
    </mask>
    <g mask="url(#mask1_0_1)">
      <circle
        cx="321"
        cy="191"
        r="65"
        transform="rotate(-180 321 191)"
        stroke={foreground}
        stroke-width="50"
        stroke-miterlimit="16"
      />
    </g>
    <mask
      id="path-5-outside-1_0_1"
      maskUnits="userSpaceOnUse"
      x="361"
      y="187"
      width="50"
      height="134"
      fill="black"
    >
      <rect fill="white" x="361" y="187" width="50" height="134" />
      <path d="M361 191H411V321H361V191Z" />
    </mask>
    <path d="M361 191H411V321H361V191Z" fill={foreground} />
    <path
      d="M361 191V195H411V191V187H361V191Z"
      fill={foreground}
      mask="url(#path-5-outside-1_0_1)"
    />
    <mask
      id="path-7-outside-2_0_1"
      maskUnits="userSpaceOnUse"
      x="101"
      y="191"
      width="50"
      height="134"
      fill="black"
    >
      <rect fill="white" x="101" y="191" width="50" height="134" />
      <path d="M101 191H151V321H101V191Z" />
    </mask>
    <path d="M101 191H151V321H101V191Z" fill={foreground} />
    <path
      d="M151 321V317H101V321V325H151V321Z"
      fill={foreground}
      mask="url(#path-7-outside-2_0_1)"
    />
    <mask
      id="path-9-outside-3_0_1"
      maskUnits="userSpaceOnUse"
      x="231"
      y="187"
      width="50"
      height="138"
      fill="black"
    >
      <rect fill="white" x="231" y="187" width="50" height="138" />
      <path d="M231 191H281V321H231V191Z" />
    </mask>
    <path d="M231 191H281V321H231V191Z" fill={foreground} />
    <path
      d="M231 191V195H281V191V187H231V191ZM281 321V317H231V321V325H281V321Z"
      fill={foreground}
      mask="url(#path-9-outside-3_0_1)"
    />
  </svg>

  <!-- <svg
  width="512"
  height="512"
  viewBox="0 0 512 512"
  fill="none"
  xmlns="http://www.w3.org/2000/svg"
  class={`aspect-square ${className}`}
>
  <rect width="512" height="512" fill={background} />

  <mask
    id="mask0_0_1"
    style="mask-type:alpha"
    maskUnits="userSpaceOnUse"
    x="101"
    y="321"
    width="310"
    height="130"
  >
    <rect x="101" y="321" width="310" height="130" fill="white" />
  </mask>
  <g mask="url(#mask0_0_1)">
    <circle
      cx="191"
      cy="321"
      r="65"
      stroke={foreground}
      stroke-width="50"
      stroke-miterlimit="16"
    />
  </g>

  <mask
    id="mask1_0_1"
    style="mask-type:alpha"
    maskUnits="userSpaceOnUse"
    x="101"
    y="61"
    width="310"
    height="130"
  >
    <rect x="101" y="61" width="310" height="130" fill="white" />
  </mask>
  <g mask="url(#mask1_0_1)">
    <circle
      cx="321"
      cy="191"
      r="65"
      stroke={foreground}
      stroke-width="50"
      stroke-miterlimit="16"
    />
  </g>

  <mask
    id="mask2_0_1"
    style="mask-type:alpha"
    maskUnits="userSpaceOnUse"
    x="101"
    y="191"
    width="310"
    height="130"
  >
    <rect x="101" y="191" width="310" height="130" fill="white" />
  </mask>
  <g mask="url(#mask2_0_1)">
    <rect
      x="126"
      y="166"
      width="130"
      height="180"
      stroke={foreground}
      stroke-width="50"
    />
    <rect
      x="256"
      y="166"
      width="130"
      height="180"
      stroke={foreground}
      stroke-width="50"
    />
  </g>
</svg> -->
{/if}
