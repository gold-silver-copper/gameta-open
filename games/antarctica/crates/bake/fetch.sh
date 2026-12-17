#!/usr/bin/env bash
# Downloads every source antarctica-bake reads into DIR, from public URLs:
#   rema/   REMA v2.0 mosaics (Polar Geospatial Center, CC BY 4.0): 1 km and 500 m
#           whole-continent DEMs and twenty-one 32 m tiles, the *_dem.tif of each extracted
#   geoid/  EGM96 geoid undulations on a 15-minute grid (NGA, public domain, from cdn.proj.org)
#   rock/   SCAR ADD rock outcrop polygons v7.10 (CC BY 4.0), 16 ArcGIS JSON pages in EPSG:3031
#   gaz/    SCAR Composite Gazetteer of Antarctica (AADC, CC BY 4.0), CSV
#   blueice/ Blue ice areas (Hui and Scambos, USAP-DC doi:10.15784/601742, CC BY 4.0), the shapefile as
#           Quantarctica 3 serves it (USAP-DC's own download sits behind a captcha)
#   its_live/  ITS_LIVE v2 Antarctic velocity mosaic, 120 m (NASA MEaSUREs, CC0; Gardner et al. 2024,
#           doi:10.5067/JQ6337239C96): vx and vy (5.1 GB each) and the floating-ice mask
# A file already there at its full size is kept. Usage: fetch.sh DIR
set -euo pipefail
dir=${1:?usage: fetch.sh DIR}
mkdir -p "$dir"/{rema/32m,geoid,rock,gaz,its_live,blueice}
cd "$dir"

rema=https://data.pgc.umn.edu/elev/dem/setsm/REMA/mosaic/v2.0
tiles32="17_33 17_34 17_35 18_33 18_34 18_35 31_18 32_18 24_32 25_32 50_33 50_34 42_06 43_06 20_34 21_34 21_35 27_14 27_15 28_15 32_20"

# get URL FILE: downloads URL to FILE unless FILE already has the size the server reports,
# carrying on from a partial FILE.part.
get() {
    local url=$1 file=$2 want have
    want=$(curl -sfIL "$url" | tr -d '\r' | awk 'tolower($1)=="content-length:"{n=$2} END{print n}')
    have=$(stat -c %s "$file" 2>/dev/null || echo 0)
    if [[ -n $want && $have == "$want" ]]; then return; fi
    echo "fetch: $url" >&2
    curl -sfL --retry 3 -C - -o "$file.part" "$url"
    have=$(stat -c %s "$file.part")
    if [[ -n $want && $have != "$want" ]]; then
        echo "fetch: $file is $have bytes, the server said $want" >&2
        exit 1
    fi
    mv "$file.part" "$file"
}

# dem ARCHIVE MEMBER: extracts MEMBER from ARCHIVE once.
dem() {
    if [[ ! -s $2 ]]; then tar -xzf "$1" -C "$(dirname "$2")" "$(basename "$2")"; fi
}

get "$rema/1km/rema_mosaic_1km_v2.0_filled_cop30.tar.gz" rema/rema_mosaic_1km_v2.0_filled_cop30.tar.gz
dem rema/rema_mosaic_1km_v2.0_filled_cop30.tar.gz rema/rema_mosaic_1km_v2.0_filled_cop30_dem.tif
get "$rema/500m/rema_mosaic_500m_v2.0_filled_cop30.tar.gz" rema/rema_mosaic_500m_v2.0_filled_cop30.tar.gz
dem rema/rema_mosaic_500m_v2.0_filled_cop30.tar.gz rema/rema_mosaic_500m_v2.0_filled_cop30_dem.tif
for t in $tiles32; do
    get "$rema/32m/$t/${t}_32m_v2.0.tar.gz" "rema/32m/${t}_32m_v2.0.tar.gz"
    dem "rema/32m/${t}_32m_v2.0.tar.gz" "rema/32m/${t}_32m_v2.0_dem.tif"
done

get https://cdn.proj.org/us_nga_egm96_15.tif geoid/us_nga_egm96_15.tif

its=https://its-live-data.s3.amazonaws.com/velocity_mosaic/v2/static/cog/ITS_LIVE_velocity_120m_RGI19A_0000_v02
for k in floatingice vx vy; do
    get "${its}_$k.tif" "its_live/ITS_LIVE_velocity_120m_RGI19A_0000_v02_$k.tif"
done

blue='https://media.npolar.no/download/quantarctica/Quantarctica3/Glaciology/Blue%20Ice/BlueIceAreas'
for k in shp shx dbf prj; do
    get "$blue.$k" "blueice/BlueIceAreas.$k"
done

rock='https://services7.arcgis.com/tPxy1hrFDhJfZ0Mf/ArcGIS/rest/services/Medium_resolution_vector_polygons_of_Antarctic_rock_outcrop/FeatureServer/0/query?where=1%3D1&outFields=FID&outSR=3031&f=json&resultRecordCount=2000&orderByFields=FID'
for o in $(seq 0 2000 30000); do
    if [[ ! -s rock/p$o.json ]]; then
        echo "fetch: rock outcrop page $o" >&2
        curl -sf --retry 3 -o "rock/p$o.json.part" "$rock&resultOffset=$o"
        mv "rock/p$o.json.part" "rock/p$o.json"
    fi
done

if [[ ! -s gaz/cga.csv ]]; then
    echo "fetch: gazetteer" >&2
    curl -sf --retry 3 -o gaz/cga.csv.part 'https://data.aad.gov.au/geoserver/aadc/wfs?service=WFS&version=1.0.0&request=GetFeature&typeName=aadc:SCAR_CGA_PLACE_NAMES&outputFormat=csv&propertyName=place_name_mapping,latitude,longitude,altitude,feature_type_name,scar_common_id,country_name,relic_flag,is_deleted'
    mv gaz/cga.csv.part gaz/cga.csv
fi

rows=$(($(wc -l < gaz/cga.csv) - 1))
echo "fetch: done in $dir (gazetteer $rows rows; REMA $(ls rema/32m/*_dem.tif | wc -l) of 20 32 m tiles)" >&2
