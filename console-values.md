# Values for the console commands

The long lists that go with the [console command reference](console-commands.md). They are
read from the files of the game by `list_console_values`; do not edit them by hand. Letter
case does not matter anywhere in them.

- [Multiplayer chronicles](#multiplayer-chronicles): `chronicle`, `jump`
- [Chronicle flags](#chronicle-flags): `getchronflag`, `setchronflag`, `clearchronflag`
- [Levels and scenes](#levels-and-scenes): `level`, `map`
- [Camera paths](#camera-paths): `loadpath`
- [Texts](#texts): `read`
- [Particle emitters](#particle-emitters): `emit`
- [Templates](#templates): `addthing`, `shapeshift`, `throwgib`

## Multiplayer chronicles

Their places can be looked at, but there is no multiplayer game to play in them. A dash
under *First scene* means the place opens with its standing furniture only.

### `mp_cursedarkness`

| # | Location | Level | First scene | Entrances |
| ---: | --- | --- | --- | --- |
| 0 | `MossyHearth` | `P1_INN4` | `INN4_CTD_1_1` | `0` from Temesvar |
| 1 | `Temesvar` | `p1_nqtr` | `NQTR_CTD_1_1` | `0`; `1` from Catacombs1; `2` from MossyHearth; `3` from Oubliette; `4` from SorvenaCottage; `15` |
| 2 | `SorvenaCottage` | `p1_rabi` | `RABI_CTD_1_1` | `0` from Temesvar |
| 3 | `Oubliette` | `p1_oubl` | `OUBL_CTD_2_1` | `0` from Temesvar |
| 4 | `Catacombs1` | `p1_jos1` | `JOS1_CTD_3_1` | `0` from Temesvar; `1` from Catacombs2 |
| 5 | `Catacombs2` | `p1_jos2` | `JOS2_CTD_3_1` | `0` from Catacombs1; `1` from Catacombs3; `2` |
| 6 | `Catacombs3` | `p1_jos3` | `JOS3_CTD_3_1` | `0` from Catacombs2; `2`; `10`; `11`; `12`; `13`; `14`; `15` |

### `mp_dainn`

| # | Location | Level | First scene | Entrances |
| ---: | --- | --- | --- | --- |
| 0 | `DarkAgesInn` | `P1_INN4` | — | `0` |

### `mp_leavesthree`

| # | Location | Level | First scene | Entrances |
| ---: | --- | --- | --- | --- |
| 0 | `BarclayLobby` | `N1_LOBY` | `LOBY_LOT_1_1` | `0` from NewYorkUptown; `1`; `2` from SuiteHaven; `3` from Sewers4; `5`; `6` |
| 1 | `NewYorkDocks` | `n1_dock` | `DOCK_LOT_1_1` | `0`; `1` from GunHaven; `2` from Sewers1; `3` from NewYorkUptown; `4` from Apartment; `5` from Warehouse1; `6` from SlumRoom |
| 2 | `NewYorkUptown` | `n1_utwn` | `UTWN_LOT_9_1` | `0` from NewYorkDocks; `1`; `2` from BarclayLobby; `3` from Factory4; `4` from NewMoon; `5`; `6` |
| 3 | `Factory1` | `n1_fac1` | `FAC1_LOT_5_1` | `0` from Factory4; `1` from Factory4 |
| 4 | `Factory2` | `n1_fac2` | `FAC2_LOT_5_1` | `0` from Factory4; `1` from Factory4 |
| 5 | `Factory3` | `n1_fac3` | `FAC3_LOT_5_1` | `0` from Factory4; `1` from Factory4 |
| 6 | `Factory4` | `n1_fac4` | `FAC4_LOT_5_1` | `0` from NewYorkUptown; `1` from Factory1; `2` from Factory1; `3` from Factory2; `4` from Factory2; `5` from Factory3; `6` from Factory3; `10` |
| 7 | `Sewers1` | `N1_SEW1` | `SEW1_LOT_12_1` | `0` from NewYorkDocks; `1` from Sewers2 |
| 8 | `Sewers2` | `N1_SEW2` | `SEW2_LOT_12_1` | `0` from Sewers1; `1` from Sewers3 |
| 9 | `Sewers3` | `N1_SEW3` | `SEW3_LOT_12_1` | `0` from Sewers2; `1`; `2` from Sewers4 |
| 10 | `Sewers4` | `N1_SEW4` | `SEW4_LOT_12_1` | `0` from Sewers3; `1` from BarclayLobby |
| 11 | `Warehouse1` | `N1_WAR1` | `WAR1_LOT_11_1` | `0` from NewYorkDocks; `1` from Warehouse2; `2` from Warehouse3 |
| 12 | `Warehouse2` | `N1_WAR2` | `WAR2_LOT_11_1` | `0` from Warehouse1; `1` from Warehouse3 |
| 13 | `Warehouse3` | `N1_WAR3` | `WAR3_LOT_11_1` | `0` from Warehouse2 |
| 14 | `GunHaven` | `N1_GUNH` | `GUNH_LOT_1_1` | `0` from NewYorkDocks |
| 15 | `NewMoon` | `N1_NEWM` | `NEWM_LOT_1_1` | `0` from NewYorkUptown |
| 16 | `Apartment` | `N1_DEVN` | `DEVN_LOT_8_1` | `0` from NewYorkDocks; `15` |
| 17 | `SlumRoom` | `N1_SLUM` | `SLUM_LOT_7_1` | `0` from NewYorkDocks |
| 18 | `SuiteHaven` | `N1_SUIT` | `SUIT_LOT_1_1` | `0` from BarclayLobby |

### `mp_london_null`

| # | Location | Level | First scene | Entrances |
| ---: | --- | --- | --- | --- |
| 0 | `WestLondon` | `l1_west` | — | `0` from SocietyOfLeopold1; `1` from CurioShop; `2` from EastLondon; `3` from ClubTenebrae |
| 1 | `EastLondon` | `l1_east` | — | `0` from WestLondon; `1` from TowerOfLondon1; `2` from Bridge; `3` from CargoShip; `4` from Brothel |
| 2 | `SocietyOfLeopold3` | `L1_SOC3` | — | `0`; `1` from SocietyOfLeopold2 |
| 3 | `SocietyOfLeopold2` | `L1_SOC2` | — | `0` from SocietyOfLeopold3; `1` from SocietyOfLeopold1 |
| 4 | `SocietyOfLeopold1` | `L1_SOC1` | — | `0` from WestLondon; `1` from SocietyOfLeopold2 |
| 5 | `TowerOfLondon1` | `l1_tol1` | — | `0` from EastLondon; `1` from TowerOfLondon2 |
| 6 | `TowerOfLondon2` | `l1_tol2` | — | `0` from TowerOfLondon1; `1` from TowerOfLondon3 |
| 7 | `TowerOfLondon3` | `l1_tol3` | — | `0` from TowerOfLondon2; `1` from TowerOfLondon4 |
| 8 | `TowerOfLondon4` | `l1_tol4` | — | `0` from TowerOfLondon3 |
| 9 | `Bridge` | `l1_havn` | — | `0` from EastLondon; `15` |
| 10 | `Brothel` | `l1_brot` | — | `0` from EastLondon; `1` from SetiteTemple1 |
| 11 | `SetiteTemple1` | `L1_SET1` | — | `0` from Brothel; `1` from SetiteTemple2 |
| 12 | `SetiteTemple2` | `L1_SET2` | — | `0` from SetiteTemple1; `1` from SetiteTemple3 |
| 13 | `SetiteTemple3` | `L1_SET3` | — | `0` from SetiteTemple2; `1` from SetiteTemple4 |
| 14 | `SetiteTemple4` | `L1_SET4` | — | `0` from SetiteTemple3 |
| 15 | `CurioShop` | `L1_CURI` | — | `0` from WestLondon |
| 16 | `ClubTenebrae` | `L1_TEN1` | — | `0` from WestLondon |
| 17 | `CargoShip` | `L1_CARG` | — | `0` from EastLondon |

### `mp_new_york_null`

| # | Location | Level | First scene | Entrances |
| ---: | --- | --- | --- | --- |
| 0 | `NewYorkDocks` | `n1_dock` | — | `0`; `1` from GunHaven; `2` from Sewers1; `3` from NewYorkUptown; `4` from DevNullApartment; `5` from GiovanniWarehouse1; `6` |
| 1 | `NewYorkUptown` | `n1_utwn` | — | `0` from NewYorkDocks; `1` from Sewers4; `2` from BarclayLobby; `3` from OrsiFactory4; `4` from NewMoon; `5` from CathedralOfFlesh1; `6` from BarclayStorageRoom |
| 2 | `OrsiFactory1` | `n1_fac1` | — | `0` from OrsiFactory4; `1` from OrsiFactory4 |
| 3 | `OrsiFactory2` | `n1_fac2` | — | `0` from OrsiFactory4; `1` from OrsiFactory4 |
| 4 | `OrsiFactory3` | `n1_fac3` | — | `0` from OrsiFactory4; `1` from OrsiFactory4 |
| 5 | `OrsiFactory4` | `n1_fac4` | — | `0` from NewYorkUptown; `1` from OrsiFactory1; `2` from OrsiFactory1; `3` from OrsiFactory2; `4` from OrsiFactory2; `5` from OrsiFactory3; `6` from OrsiFactory3; `10` |
| 6 | `Sewers1` | `N1_SEW1` | — | `0` from NewYorkDocks; `1` from Sewers2 |
| 7 | `Sewers2` | `N1_SEW2` | — | `0` from Sewers1; `1` from Sewers4 |
| 8 | `Sewers3` | `N1_SEW3` | — | `0`; `1`; `2` |
| 9 | `Sewers4` | `N1_SEW4` | — | `0` from Sewers2; `1` from NewYorkUptown |
| 10 | `GiovanniWarehouse1` | `N1_WAR1` | — | `0` from NewYorkDocks; `1` from GiovanniWarehouse2; `2` from GiovanniWarehouse3 |
| 11 | `GiovanniWarehouse2` | `N1_WAR2` | — | `0` from GiovanniWarehouse1; `1` from GiovanniWarehouse3 |
| 12 | `GiovanniWarehouse3` | `N1_WAR3` | — | `0` from GiovanniWarehouse2 |
| 13 | `CathedralOfFlesh1` | `N1_FLS1` | — | `0` from NewYorkUptown; `1` from CathedralOfFlesh2; `2` from CathedralOfFlesh3 |
| 14 | `CathedralOfFlesh2` | `N1_FLS2` | — | `0` from CathedralOfFlesh1 |
| 15 | `CathedralOfFlesh3` | `N1_FLS3` | — | `0` from CathedralOfFlesh2; `1` from CathedralOfFlesh1 |
| 16 | `GunHaven` | `N1_GUNH` | — | `0` from NewYorkDocks |
| 17 | `OrsiPenthouse` | `N1_ORSI` | — | `0` from BarclayLobby |
| 18 | `NewMoon` | `N1_NEWM` | — | `0` from NewYorkUptown |
| 19 | `DevNullApartment` | `N1_DEVN` | — | `0` from NewYorkDocks; `15` |
| 20 | `BarclayLobby` | `N1_LOBY` | — | `0` from NewYorkUptown; `1` from OrsiPenthouse; `2`; `3`; `5`; `6` |
| 21 | `BarclayStorageRoom` | `N1_STOR` | — | `0` from NewYorkUptown |

### `mp_prague_null`

| # | Location | Level | First scene | Entrances |
| ---: | --- | --- | --- | --- |
| 0 | `OldTown` | `P1_OLDT` | — | `0`; `1` from Haven; `2` from University; `3` from EastGateNight; `4` from Convent; `5` from StThomas; `7` from VysMountain; `8` from JudithBridge; `9` from Smithy; `10` from Inn4Stags; `11` from NQuarter; `12` |
| 1 | `Convent` | `P1_CNVT` | — | `0`; `1` from OldTown |
| 2 | `University` | `P1_UNIV` | — | `0` from OldTown |
| 3 | `StThomas` | `P1_STHM` | — | `0` from OldTown |
| 4 | `EastGateNight` | `P1_EGNT` | — | `0`; `1` from SilverMinesNight; `2` from OldTown |
| 5 | `Smithy` | `P1_SMTY` | — | `0` from OldTown |
| 6 | `Inn4Stags` | `P1_INN4` | — | `0` from OldTown |
| 7 | `JudithBridge` | `P1_JUDB` | — | `0` from OldTown; `1` from GoldenLane; `2` from PragueCastle; `3` from PetrinHill |
| 8 | `Unorna` | `P1_UNOR` | — | `0` from GoldenLane |
| 9 | `Haven` | `P1_HAVN` | — | `0` from OldTown; `1`; `15` |
| 10 | `PetrinHill` | `P1_HILL` | — | `0` from JudithBridge; `1` from Monastery |
| 11 | `AnezkaRoom` | `P1_ANZK` | — | `0` |
| 12 | `NQuarter` | `p1_nqtr` | — | `0` from OldTown; `1` from JosefTunnels; `2`; `3`; `4`; `15` |
| 13 | `PragueCastle` | `P1_CAST` | — | `0` from JudithBridge; `1` from PrinceBrandl; `2` |
| 14 | `PrinceBrandl` | `P1_PRIN` | — | `0` from PragueCastle; `1` |
| 15 | `GoldenLane` | `P1_GOLD` | — | `0` from JudithBridge; `1` from Unorna; `2` from ArdanChantry; `3` from JosefTunnels2 |
| 16 | `SilverMinesNight` | `P1_SIMN` | — | `0` from EastGateNight; `1` from SilverMines2; `2` from SilverMines3; `3` from SilverMines2 |
| 17 | `SilverMines2` | `P1_SIM2` | — | `0` from SilverMinesNight; `1` from SilverMines3; `2` from SilverMinesNight |
| 18 | `SilverMines3` | `P1_SIM3` | — | `0` from SilverMines2; `1` from SilverMinesNight |
| 19 | `Monastery` | `P1_MON1` | — | `0` from PetrinHill; `1` from Monastery2 |
| 20 | `Monastery2` | `P1_MON2` | — | `0` from Monastery; `1` from Monastery3 |
| 21 | `Monastery3` | `P1_MON3` | — | `0` from Monastery2 |
| 22 | `ArdanChantry` | `p1_arc1` | — | `0` from GoldenLane; `1` from ArdanChantry2 |
| 23 | `ArdanChantry2` | `p1_arc2` | — | `0` from ArdanChantry; `1` from ArdanChantry3 |
| 24 | `ArdanChantry3` | `p1_arc3` | — | `0` from ArdanChantry2; `1` from ArdanChantry4 |
| 25 | `ArdanChantry4` | `p1_arc4` | — | `0` from ArdanChantry3 |
| 26 | `JosefTunnels` | `p1_jos1` | — | `0` from NQuarter; `1` from JosefTunnels2 |
| 27 | `JosefTunnels2` | `p1_jos2` | — | `0` from JosefTunnels; `1` from JosefTunnels3; `2` from GoldenLane |
| 28 | `JosefTunnels3` | `p1_jos3` | — | `0` from JosefTunnels2; `2`; `10`; `11`; `12`; `13`; `14`; `15` |
| 29 | `VysCastle1` | `P2_VYC1` | — | `0` from VysMountain; `1` from VysCastle2 |
| 30 | `VysCastle2` | `P2_VYC2` | — | `0` from VysCastle1; `1` from VysCastle3 |
| 31 | `VysCastle3` | `P2_VYC3` | — | `0` from VysCastle2; `1` from VysCastle4 |
| 32 | `VysCastle4` | `P2_VYC4` | — | `0` from VysCastle3 |
| 33 | `VysMountain` | `P2_VYSM` | — | `0` from OldTown; `1` from VysCastle1 |

### `mp_princemansion`

| # | Location | Level | First scene | Entrances |
| ---: | --- | --- | --- | --- |
| 0 | `PrinceMansion` | `V1_ORSI` | — | `0` |

### `mp_raveclub`

| # | Location | Level | First scene | Entrances |
| ---: | --- | --- | --- | --- |
| 0 | `RaveClub` | `L1_TEN1` | — | `0` |

### `mp_vienna_null`

| # | Location | Level | First scene | Entrances |
| ---: | --- | --- | --- | --- |
| 0 | `NorthernRingStrasse` | `V1_NRTH` | — | `0`; `1` from Church; `2` from OutterStradt; `3` |
| 1 | `InnerStradt` | `V1_INNR` | — | `0` from EasternRingStrasse, OutterStradt; `1` from WesternRingStrasse, OutterStradt; `2` from InnerHouse; `3` from TeutonicKnightBase1; `5` from InnerHouse |
| 2 | `OutterStradt` | `V1_OUTR` | — | `0` from InnerStradt; `1` from InnerStradt; `2` from WesternRingStrasse; `3` from NorthernRingStrasse; `4` from EasternRingStrasse; `5` from SouthernRingStrasse; `6` from WeaponSmith |
| 3 | `Stephansdom1` | `V1_STE1` | — | `0` from InnerStradt; `1` from Stephansdom2 |
| 4 | `Stephansdom2` | `V1_STE2` | — | `0` from Stephansdom1; `1` from Stephansdom3 |
| 5 | `Stephansdom3` | `V1_STE3` | — | `0` from Stephansdom2 |
| 6 | `EasternRingStrasse` | `V1_EAST` | — | `0` from InnerStradt, OutterStradt; `1` from GreenfrogInn; `2` from OrderOfHermes |
| 7 | `OrderOfHermes` | `V1_ORDR` | — | `0` from EasternRingStrasse |
| 8 | `GreenfrogInn` | `V1_FROG` | — | `0` from EasternRingStrasse |
| 9 | `TeutonicKnightBase1` | `v1_teu1` | — | `0` from InnerStradt; `1` from TeutonicKnightBase2 |
| 10 | `TeutonicKnightBase2` | `v1_teu2` | — | `0` from TeutonicKnightBase1; `1` from TeutonicKnightBase3 |
| 11 | `TeutonicKnightBase3` | `v1_teu3` | — | `0` from TeutonicKnightBase2; `1` from TeutonicKnightBase4 |
| 12 | `TeutonicKnightBase4` | `v1_teu4` | — | `0` from TeutonicKnightBase3; `1` |
| 13 | `WesternRingStrasse` | `V1_WEST` | — | `0` from OutterStradt; `1` from InnerStradt, OrsiMansion |
| 14 | `OrsiMansion` | `V1_ORSI` | — | `0` from WesternRingStrasse |
| 15 | `Church` | `V1_HAVN` | — | `0` from NorthernRingStrasse; `15` |
| 16 | `WeaponSmith` | `V1_WEAP` | — | `0` from OutterStradt |
| 17 | `InnerHouse` | `V1_ROOF` | — | `0` from InnerStradt; `1` from InnerStradt |
| 18 | `SouthernRingStrasse` | `V1_SOUT` | — | `0` from OutterStradt; `1` from HausDeHexe1 |
| 19 | `HausDeHexe1` | `V1_HHX1` | — | `0` from SouthernRingStrasse; `1` from HausDeHexe2; `2` from HausDeHexe4; `3` from HausDeHexe3; `10` |
| 20 | `HausDeHexe2` | `V1_HHX2` | — | `0` from HausDeHexe1 |
| 21 | `HausDeHexe3` | `V1_HHX3` | — | `0` from HausDeHexe1 |
| 22 | `HausDeHexe4` | `V1_HHX4` | — | `0` from HausDeHexe1 |

## Chronicle flags

The names are the ones the scripts of each chronicle use. The same number means different
things in different chronicles. Flag 1023 is used by the weather in all of them.

### `london`

```text
10 WEST_LONDONINTRO  11 WEST_MUGGERREGION  12 WEST_PINKMODERN  13 CURI_SUMNER_TALKEDONCE
14 WEST_AFTERCURIO  15 EAST_UPDATE  16 EAST_FEEDINGREGION  17 EAST_OTTOREGION  18 EAST_THEATREREGION
19 EAST_OTTOONCE  20 SUMNER_FIRSTGOODBYE  21 CURI_SUMNER_NOPINK  22 CURI_SUMNER_ALTERNATEPINK
30 TOL1_INTROREGION  40 EAST_DOCKSCENEREGION  41 EAST_BROTHELLOCATION  42 EAST_AFTERFIGHT
50 TEN1_MEETPINK  51 TEN1_MENUCONVERSATION  60 BROT_PROSTITUTEREGION  70 BROT_MEETLILY
71 BROT_MEETGUARD  80 SET1_WORSHIP  81 SET2_SETITES  82 SET4_MAIN  83 SET4_BARTER
84 SET4_LUCRETIANOTDIE  85 SET4_LUCRETIADEAD  91 TOL1_TOWERINTRO  92 TOL4_FINDHEART
400 SUMNER_TALKEDONCE  401 SUMNER_TALKEDTWICE  410 SOC1_FATHER  411 SOC3_BASEMENT
412 SOC3_MEETMEMBERS  413 SOC3_RELICS  414 SOC1_VATSBROKEN  415 SOC1_ATTACKEDLEO
416 SOC3_SOCIETYJOURNAL  417 SOC3_SOCIETYDOCUMENTS  418 SOC3_LEOJOURNAL  419 SOC_FIRSTGUN
420 SOC3_DROPPEDINVENTORY  421 SOC3_FIRSTMEMBER  430 CARG_STOWAWAY  431 CARG_INTERPOL
```

### `mp_cursedarkness`

```text
1 TEMESVAR_TALKEDBEGGAR  2 TEMESVAR_TALKEDREBECCA  3 TEMESVAR_TALKEDUDOLPHO
4 TEMESVAR_EGSECONDHALFDONE  5 TEMESVAR_TALKEDEGBLAZEJ  6 TEMESVAR_REBSECONDHALFDONE
7 TEMESVAR_TALKEDRELIQUARY  10 SORVENA_TALKEDONCE  11 SORVENA_DONE  20 OUBLIETTE_MELMOTHMEETING
21 OUBLIETTE_LECOMTELETTER  22 OUBLIETTE_BADEND  23 OUBLIETTE_GOODEND  24 OUBLIETTE_BATTLE
25 OUBLIETTE_ENDMELMOTHCONV  26 OUBLIETTE_ENDCHRON  30 RAGWICK_TALKEDONCE  40 LECOMTE_TALKEDONCE
41 LECOMTE_MONOCLERETRIEVED  42 LECOMTE_ATTACKABLE  50 CATACOMBS_RELIQUARYRECOVERED
51 CATACOMBS_DOOROPEN  52 CATACOMBS_INDUNGEON  100 CTD_TEXTINTRO
```

### `mp_leavesthree`

```text
1 LOBY_MEETBILL  2 LOBY_MEETDOMINIC  3 LOBY_PRIMOGEN  4 LOBY_PRIMOGENGONE  5 LOBY_CONCLAVE
6 LOBY_CONCLAVE_JUMP  7 LOBY_BILLRING  8 LOBY_BILLPLANTRING  9 LOBY_END  10 LOBY_SCAPEGOATS
11 LOBY_SCAPEGOATS_JUMP  12 LOBY_JUMPTOSUNROOM  13 LOBY_PRIMOGENHIDDEN  14 LOBY_ENDCHRON
18 FAC4_LUKESAVE  20 SLUM_DOMINIC  30 UTWN_BILLSPAWNEDIN  31 UTWN_BLOODHUNT  32 UTWN_TALKEDBILL
33 UTWN_ADVANCE  34 UTWN_JUMPTOLOBBY  35 UTWN_CHANGESCENE_9_1  36 UTWN_AFTERFACTORY_JUMP
40 WAR_TALKEDSMASHFACE  41 WAR_FOUNDPACT  42 WAR_KEEPPACT  43 WAR_QUESTCOMPLETE
50 SUIT_DONECHANGING  51 SUIT_HITTEXT  90 LOBY_OPENHAVEN  100 LOBY_CHANGESCENE_2_1
101 LOBY_CHANGESCENE_3_1  102 LOBY_CHANGESCENE_5_1  110 LOT_JUMPTOAPARTMENT  200 LOT_TEXTINTRO
```

### `new_york`

```text
10 DOCK_MEETGEORGE  11 DOCK_SABBATATTACK  12 DOCK_FLYTHROUGH  13 DOCK_HOMELESS
20 STOR_MEETALEXANDRA  21 STOR_HAVEPAINTING  22 STOR_SPAWNGOONS  450 GUNH_FIRSTHANK
451 EMELIA_TALKEDONCE  452 EMELIA_TALKEDTWICE  453 EMELIA_FIRSTGOODBYE  460 ORSI_PALETTERECOVERED
470 SEW1_ENTERSEWER  471 SEW1_SUBWAY  472 SEW4_CHAMBER  480 DEVN_MEETDEV  481 DEVN_GETCODES
490 LOBY_FREDVARNEY  500 FLS2_LIBUSSACRAZED  501 FLS2_MEETVUK  502 FLS3_LIBUSSAHELP  503 FLS1_VUK
504 FLS1_INTRO  505 FLS3_CHILDTOUCH  506 FLS3_WALLINTRO  507 FLS3_DOOROPEN  510 SEW3_LAKESCENE
511 SEW1_NOSFERATU  512 SEW2_ARTWORK  513 SEW4_ATTACHTRANS  520 WAR1_SMACK  521 WAR1_THORNEGUNFIRE
522 WAR3_BIGAL  523 WAR1_THORNEGONE  524 WAR3_ALLEDGER  525 WAR1_ENTRYLINES  530 FAC4_ORSITALKED
531 FAC4_TRIPLETSTALKED  540 UTWN_GOONREGION  541 UTWN_OUTSIDECATHEDRAL  542 UTWN_GETUPVUK
543 UTWN_TOOLATE
```

### `prague`

```text
10 CNVT_OTHERROOMREGION  11 CNVT_FIRSTSZLACHTADEAD  12 CNVT_GEZACONVERSATION
13 CNVT_REEQUIPCHRISTOF  14 CNVT_ATTACKCONVERSATION  15 CNVT_OPENINGSCENE  16 CTDY_ANEZKATALK
17 CTDY_AFTERMINES  18 CTDY_FIRSTTIME  19 ANZK_LOCKETSCENE  20 OLDT_ECATERINAREGION
21 OLDT_ATTACKREGION  22 OTDY_RESIDENTS  23 OLDT_PREMYSLATTACK  24 OLDT_TOOLATE  25 OLDT_ATTACK
26 OLDT_FLYTHROUGH  27 OLDT_WILHEMCONVERSE  28 OLDT_TOVIENNA  29 OLDT_HAVEN
30 OLDT_FINALCONVERSATION  31 OLDT_LIBUSSAXP  32 OLDT_SHOWWILHEM  40 OTDY_OUTSMITHYREGION
41 OTDY_KNIGHT  42 OTDY_STRANGER  43 OTDY_FLYTHROUGH  50 GOLDD_REGION  51 UNORD_TALKEDONCE
52 UNORD_FLYTHROUGH  53 UNORD_LETTER  54 UNORD_FIRSTGOODBYE  55 UNOR_ASK  56 UNORD_VAMPIREGREETING
60 INN4_MINECONGRATS  61 INN4_FIRSTBARKEEP  70 STHM_GEZABLESSING  71 STHM_HERORETURN
80 HAVN_ANEZKASCENE  81 HAVN_SERENASCENE  100 UNIV_ECATERINAREGION  101 UNIV_ECATERINAVITAE
102 UNIV_ECATERINAGOLEM  103 UNIV_READLETTER  104 UNIV_CHRISTOFDESTROY  105 UNIV_SHUNANSWER
106 UNIV_CONVDONE  107 UNIV_DERAIL  108 UNIV_VIENNA  110 PRIN_REGION  111 PRIN_RELIQUARY
120 JIRI_TALKEDONCE  121 SMTY_MINECONGRATS  122 SMYD_FLYTHROUGH  123 JIRI_TALKEDAFTERUNORNA
130 JUDB_TRAINFEED  131 JUDB_AFTERFEEDCONV  132 JUDB_VISITCONVERSATION  500 EGAT_OUTSIDEREGION
501 EGAT_EXITREGION  502 EGAT_FIRSTKNIGHTS  503 EGAT_KNIGHTSCHIDE  504 EGAT_KNIGHTSAHZRA
510 SIM1_STENCHREGION  511 SIM1_BODYREGION  512 SIM1_RATATTACK  513 SIM2_SHIELDREMARKS
520 SIM2_ALTEXITTAKEN  521 SIM3_ALTEXITTAKEN  522 SIM4_ALTEXITTAKEN  530 SIM4_AHZRAREGION
531 SIM4_AHZRADEAD  532 SIM4_LOCKETRECOVERED  600 HILL_REGION  601 HILL_GARINOLREGION
602 HILL_REGION2  610 MON1_OURMISSIONREGION  611 MON1_STRANGECLANREGION  612 MON1_MURALREGION
613 MON1_FINALDEATHREGION  614 MON1_CAPPREGION  615 MON1_EXPERIMENTREGION  616 MON1_FIGHTREGION
620 MON2_DARKWORSHIPREGION  621 MON1_EARTHENFLOORREGION  630 MON3_GARINOLDOORREGION
631 MON3_GARINOLKEYRECOVERED  632 MON3_GARINOLDOOROPENED  633 MON3_LAMIAKEYRECOVERED
634 MON3_MERCURIODOOROPENED  635 MON3_MERCURIOREGION  636 MON3_MERCURIODEAD
637 MON3_NODFRAGMENTRECOVERED  638 MON3_JOURNALRECOVERED  639 MON3_MERCURIOJOURNAL  640 MON3_APOLOGY
700 NQTR_MENDELREGION  701 NQTR_GOLEMDEAD  702 NQTR_SHEMRECOVERED  703 NQTR_MENDELREGION2
704 NQTR_JOSEFREGION  705 NQTR_JOSEFVITAE  706 NQTR_JOSEFTUNNELSOPEN  707 NQTR_GOLEMSCENE
708 NQTR_TOOLATE  719 JOS2_GOLDENLANEEXIT  720 JOS3_VACLAVREGION  721 JOS3_VACLAVDEAD
722 JOS3_RELIQUARYRECOVERED  800 ARC1_SHOPBUTAMASK  801 ARC1_TREE1REGION  802 ARC1_TREE2REGION
803 ARC1_TREE3REGION  810 ARC2_PRISON  811 ARC2_MANIFESTRECOVERED  820 ARC3_GARGOYLE
821 ARC3_GARGOYLEDEAD  822 ARC3_ERIK  830 ARC4_ARDANREGION  831 ARC4_ARDANDEAD
```

### `prague2`

```text
1 UNIV_ECATERINAVYS  10 EGNT_PRAGUE2INTRO  20 OLDT_FLYTHROUGH  30 VYSM_PARAPET  31 VYC1_REVENANT
32 VYC3_VOZHDINTRO  33 VYC4_FINAL
```

### `vienna`

```text
10 OUTR_FLYTHROUGH  20 NRTH_EXITSCLOSED  50 TEU4_ORSIFAREWELL  51 TEU4_KNIGHTREGION
60 TEU2_AINKURNREGION  61 TEU2_WARROOMREGION  62 TEU2_AINKURNVISION  63 TEU1_ADVANCE
70 TEU2_AMULETRECOVERED  71 SOUT_GATELINESAID  72 ORDR_AMULETCHARGED  73 ORDR_JOURNALCONV
75 WEAP_TALKEDONCE  78 WEST_PARTYREGION  80 ORSI_ORSICONVERSATION  81 ORSI_FLYTHROUGH
90 ORDR_TALKEDONCE  100 FROG_TRIPLETSCONVERSATION  101 FROG_INTRO  150 ORSIINVITATION
160 SOUT_LOOKREGION  200 STE3_LUTHERTALKED  201 STE3_LUTHERDEAD  202 STE3_PORTRAIT
203 STE3_SKYLIGHTOPEN  204 STE1_GEARMOVED  205 STE3_DARKHUNTER  206 STE1_SERENABURN
207 STE3_SHADOWS  300 HHX1_ARCPIECE1RECOVERED  301 HHX1_ARCPIECE2RECOVERED
302 HHX1_ARCPIECE3RECOVERED  303 HHX1_ARCPIECE1PLACED  304 HHX1_ARCPIECE2PLACED
305 HHX1_ARCPIECE3PLACED  306 HHX1_FINDARCANULUM  307 HHX1_ENTRYWAY  308 ORDR_ETRIUSJOURNAL
309 HHX1_VIRSTANIA  310 HHX1_TELEPORTIN  320 HHX3_LABS  321 HHX4_LIBRARY
```

## Levels and scenes

### Levels (112)

For `level`. Each has a scene of the same name for `map`, with its standing furniture and
entrances. The start of a name is the place: `p1` and `p2` Prague, `v1` Vienna, `l1` London,
`n1` New York.

```text
l1_brot  l1_carg  l1_curi  l1_east  l1_havn  l1_set1  l1_set2  l1_set3  l1_set4  l1_soc1  l1_soc2
l1_soc3  l1_ten1  l1_tol1  l1_tol2  l1_tol3  l1_tol4  l1_west  n1_devn  n1_dock  n1_fac1  n1_fac2
n1_fac3  n1_fac4  n1_fls1  n1_fls2  n1_fls3  n1_gunh  n1_loby  n1_newm  n1_orsi  n1_sew1  n1_sew2
n1_sew3  n1_sew4  n1_slum  n1_stor  n1_suit  n1_utwn  n1_war1  n1_war2  n1_war3  p1_anzk  p1_arc1
p1_arc2  p1_arc3  p1_arc4  p1_cast  p1_cnvt  p1_ctdy  p1_egat  p1_egnt  p1_gold  p1_goldd  p1_havn
p1_hill  p1_hilld  p1_in4d  p1_inn4  p1_jos1  p1_jos2  p1_jos3  p1_judb  p1_judbd  p1_mon1  p1_mon2
p1_mon3  p1_nqtr  p1_oldt  p1_otdy  p1_oubl  p1_prin  p1_rabi  p1_sim1  p1_sim2  p1_sim3  p1_simn
p1_smty  p1_smyd  p1_sthm  p1_univ  p1_unor  p1_unord  p2_oldt  p2_vyc1  p2_vyc2  p2_vyc3  p2_vyc4
p2_vysm  v1_east  v1_frog  v1_havn  v1_hhx1  v1_hhx2  v1_hhx3  v1_hhx4  v1_innr  v1_nrth  v1_ordr
v1_orsi  v1_outr  v1_roof  v1_sout  v1_ste1  v1_ste2  v1_ste3  v1_teu1  v1_teu2  v1_teu3  v1_teu4
v1_weap  v1_west
```

### Opening scenes (136)

For `map`. A place opens with one of these when the player first comes to it, so `map` loads
the place whole, as a part of its chronicle.

```text
anzk_8_4  arc1_17_1  arc2_17_1  arc3_17_1  arc4_17_1  brot_29_1  carg_32_1  cast_15_1  cnvt_3_1
ctdy_4_1  curi_28_4  devn_33_2  devn_lot_8_1  dock_33_1  dock_lot_1_1  east_28_1  egat_5_1
egnt_25_1  fac1_37_4  fac1_lot_5_1  fac2_37_4  fac2_lot_5_1  fac3_37_4  fac3_lot_5_1  fac4_37_4
fac4_lot_5_1  fls1_40_1  fls2_40_1  fls3_40_1  frog_20_1  gold_7_1  goldd_4_1  gunh_35_1
gunh_lot_1_1  havn_20_1  havn_25_1  havn_28_1  havn_7_7  hhx1_23_1  hhx2_23_1  hhx3_23_1  hhx4_23_1
hill_7_1  hilld_4_1  in4d_4_1  inn4_7_1  inn4_ctd_1_1  innr_20_1  jos1_15_1  jos1_ctd_3_1  jos2_15_1
jos2_ctd_3_1  jos3_15_1  jos3_ctd_3_1  judb_7_1  judbd_4_1  loby_33_1  loby_lot_1_1  mon1_8_2
mon2_8_2  mon3_8_3  newm_37_4  newm_lot_1_1  nqtr_11_1  nqtr_ctd_1_1  nrth_23_1  oldt_25_1  oldt_7_1
ordr_20_1  orsi_20_5  orsi_37_4  otdy_4_1  oubl_ctd_2_1  outr_20_1  prin_14_1  rabi_ctd_1_1
roof_20_1  set1_29_2  set2_29_2  set3_29_2  set4_29_2  sew1_35_1  sew1_lot_12_1  sew2_35_1
sew2_lot_12_1  sew3_35_1  sew3_lot_12_1  sew4_35_1  sew4_lot_12_1  sim1_5_1  sim2_5_1  sim3_5_1
simn_7_1  slum_lot_7_1  smty_7_1  smyd_4_1  soc1_27_2  soc2_27_2  soc3_27_2  sout_20_1  ste1_21_1
ste2_21_1  ste3_21_1  sthm_4_1  stor_38_1  suit_lot_1_1  ten1_28_1  teu1_22_1  teu2_22_1  teu3_22_1
teu4_22_1  tol1_30_1  tol2_30_1  tol3_30_1  tol4_30_1  univ_25_1  univ_4_1  unor_7_1  unord_4_1
utwn_33_1  utwn_lot_9_1  vest_20_1  vyc1_25_1  vyc2_25_1  vyc3_25_1  vyc4_25_1  vysm_25_1  war1_36_1
war1_lot_11_1  war2_36_1  war2_lot_11_1  war3_36_1  war3_lot_11_1  weap_20_2  west_20_5  west_28_1
```

### Later scenes (43)

For `map`. Scripts put these in place of the opening scenes as the story goes on. On its own
such a scene comes without the standing furniture and without a chronicle, and `map` finds the
level by the name alone: `havn_7_4` and `havn_11_1` get the London haven, `orsi_20_6` the New
York penthouse, and `fro1_20_1`, `hill_8_1` and `hill_13_1` no level at all.

```text
anzk_14_1  brot_31_1  cnvt_3_3  cnvt_7_1  ctdy_6_1  devn_36_1  east_28_4  east_30_1  east_32_1
egnt_7_1  fro1_20_1  gold_8_1  havn_11_1  havn_7_4  hill_13_1  hill_8_1  inn4_7_7  judb_7_8
loby_37_4  loby_38_1  loby_lot_12_1  loby_lot_2_1  loby_lot_3_1  loby_lot_5_1  nqtr_14_3  oldt_11_1
oldt_18_1  oldt_7_4  oldt_7_7  orsi_20_6  otdy_6_1  prin_16_1  set4_31_1  sthm_6_1  univ_14_1
univ_14_3  univ_18_1  univ_7_7  univ_8_1  univ_9_1  utwn_38_1  utwn_40_1  west_28_4
```

## Camera paths

Played by `loadpath`; the start of a name is the level it was made for.

```text
ahzralair  anezkaroom  anezkarunning  anzkchrisdreams  arc3erikfreedom  awakengetup  awakenwater
bigaloffice  bodyregionmine  brandlchair  carginterpoldie  carglilyholdchris  carglilyident
cargpananezka  cargpanship  cargstowaway  chokekazi  chrisrevealed  chrissearch  clocktowerbynight
cnvtattack  cobrachange  corpsegetup  corpsewalk  crosstoss  ctdbeggar  ctdeglansheriff
ctdeglansheriffwatch  ctdlecomte  ctdoubliette  ctdragwick  ctdrebecca  ctdsorvena  ctdudolpho
devnullarray  devnulloverhead  devnullpov  devnullside  dooropen  eastottovan  embrace
enterecaterina  entersewers  fealty  fleshpartyreaction  fls3fall  frogintro  gearmove  getupchris
getupvuk  glorifycainwindow  golem1  grapple  hankdoors  hatedventrue  hexetriusappear
hexetriuslookaterik  hexpartyreaction  hhx1arcanulum  hillbehold  infabledcarthage  intro  intro1
intro2  josefdrinksvitae  judithnight  kazinods  kazitetaandzil  knights  leovitae  libussacrazed
lobbydesk  lobbyelevator  lobbyentrance  lotbillbloodhunt  lotbillintro  lotconclave1  lotconclave2
lotdomtrip  lotlukesave  lotmeetdominic  lotshowhaven  lotslumtriplets  lotsmashface  lucretiabarter
lutherdeath  lutherpov  meetorsi  meetvuk  meetvukoverhead  mon1fight  mugger  newmoonregister
nightmare  northquarter  oldtownday  oldtownnight  opendoors  orderofhermes  orsi  orsidies
orsielevator  orsifall  orsimission  orsitoss  otdyfourstags  otdyresidents  otdystable  outsidemine
overlutheratparty  petrinhill2  pinkattack  pinkmodern  pinkrunning  prague_3_1_christoflook
prague_3_1_introcamera  prague_3_1_lookszlachta  prague_3_1_sfight  prague_3_3_bed  prague_3_3_bed2
prague_7_1_setup  praguecastle  ratattackmine  runped  savesamuelcloseup  savesamuelots  serenacast
set4lucretiavipers  sewerlakealligator  sewerlakeskiff  stenchmine  stthomasbynight  teu2maproom
transponder  underprince  univbalcony  unorna  utwnclock1  utwnclock2  utwnclock3  utwnextcathedral
utwnoutside1  utwnoutside2  v1_haushexe1  v1_hauslook  v1_orsiparty  v1_outter  vaclavpov
vukfullshot  vukhand  vukheadshot  vyc3vozhdintro  vysanezkalookatchris  vyschrisandanezka
vyschrislookatanezka  vyslibussalookatchris  vyslibussazoom  vysm_mob  vysrotatecam  vyswallsfall
wakeupchris  wall1  wall2  wall3  wall4  wall5  wall6  wall7  wall8  war3alpartyangb  war3alpov
westernringstrasse  zulofullshot  zuloheadshot
```

## Texts

Keys for `read`: the books, letters and notes of the game. Texts of every chronicle can be
opened from any of them.

### `london`

```text
SocietyJournal1  SocietyJournal2  SocietyDocument1  SocietyDocument2  SocietyDocument3
SocietyDocument4  SocietyDocument5  SocietyDocument6  SocietyDocument7  SocietyDocument8
SocietyDocument9
```

### `mp_ctd`

```text
IntroTextCTD  LeComteLetter  TheloniusJournal  Narrator_15_1_560  Narrator_15_1_561
Narrator_15_1_562  Narrator_15_1_563  Narrator_15_1_564  EndTextBadCTD  EndTextGoodCTD
```

### `mp_lot`

```text
IntroTextLOT  MirabilisMurder  EndTextBadLOT  EndTextGoodLOT  EndTextMediumLOT  EndTextNeutralLOT
```

### `new_york`

```text
AlLedger  WallOfMemory1  WallOfMemory2  WallOfMemory5  WallOfMemory6  WallOfMemory7  WallOfMemory8
WallOfMemory10  WallOfMemory11
```

### `prague`

```text
CuthbertLetter  GarinolJournal  MercurioJournal  NodFragment  AnezkaLetter  AnezkaLetter2
Narrator_15_1_560  Narrator_15_1_561  Narrator_15_1_562  Narrator_15_1_563  Narrator_15_1_564
ArdanManifest
```

### `prague2`

```text
Document1  Document2  Document3  Document4  Document5  Document6  Document7  Document8
```

### `vienna`

```text
OrsiInvitation
```

## Particle emitters

Names for `emit`.

```text
ArcDoorLine  HausTeleporter  NEWM_waterspout  activesteam  ankhs2Pad  ankhs2PadGreen  ankhs2PadRed
ankhs2PadYellow  ankhsPad  ankhsPadGreen  ankhsPadRed  ankhsPadYellow  ardanMagic  arrowTrail
bastard  beam  blackMagic  blood  blood0  blood0old  blood1  bloodMist  bloodTrail  blooddrip
bloodspray  bloodstream  blueDiscoLaser  blueElecArc  blueElecArcOne  blueElectricity  blueLaser
blueLightningOne  blueLightningTwo  blueMagic  blueSparks  blueflame  bluelightning  bubblingPotion
candleflame  celerityTrail  cigarSmoke  coldMist  dexterity2PadBlue  dexterity2PadGreen
dexterity2PadRed  dexterity2PadYellow  dexterityPadBlue  dexterityPadGreen  dexterityPadRed
dexterityPadYellow  disciplinetorch  drizzle  dust  electricRing  electricRing2  energyRing
energyRingBlue  energyRingGreen  energyRingRed  energyRingYellow  fire  fireball  fireballSmall
firespray  firestorm  flame  flameCylinder  flameDisc  flameLarge  flameLine  flameMedium
flameMediumLarge  flamePad  flamePadBlue  flamePadGreen  flamePadRed  flamePadYellow  flameRingDisc
flameSphere  flameTrail  flameTrap  flamedamage  flametest  flametest2  flametest3  flamewave
fogstream  gas  gibBlood  gibFlame  greenDiscoLaser  greenLaser  greenMagic  greenMist  greenflame
grenadeExplosion  greysmoke  handsRing  hazmatExplosion  headBlood  heavyRain  holyLine
holyWaterExplosion  houndsRing  incendExplosion  incinFlame  invshockwave  invshockwave_y
knifeTrail  lightRain  lightningCloud  liquid  magictest  moltenSplash  moltenSpray  muzzleflame
mysticBadMagic  mysticGoodMagic  mysticIdleMagic  neckBlood  objecttest  padtest  phblue  phgreen
phosFlare  phpurple  phred  phyellow  plaguewind  plaguewindexp  plaguewindexp1  plaguewindexp2
powerwave  purpleflame  purpspikewave  rain  redDiscoLaser  redLaser  redMagic  redNoiseBeam
redwavybeam  ringOfEyesBlue  ringOfEyesGreen  ringOfEyesRed  ringOfEyesYellow  ringOfFlames
ringOfFlames2  ringOfFlames3  ringOfSerpentsBlue  ringOfSerpentsGreen  ringOfSerpentsRed
ringOfSerpentsYellow  ringOfSkullsBlue  ringOfSkullsGreen  ringOfSkullsRed  ringOfSkullsYellow
ringOfWolvesBlue  ringOfWolvesGreen  ringOfWolvesRed  ringOfWolvesYellow  ringTower  ringTowerFlame
ringtest  rocketExplosion  rosettePad  rosettePadGreen  rosettePadRed  rosettePadYellow
sawToothBlue  sawToothBlueRed  sawToothGreen  sawToothPad  sawToothYellow  shockflame
shockflamegreen  shockrings  shocktest  shockwave  smokebeam  smokebeam2  smokeplume  smokepuff
snow  sparks  steam  steamJet  steamblast  swirlingSkullsBlue  swirlingSkullsGreen
swirlingSkullsPad  swirlingSkullsRed  swirlingSkullsYellow  testspurt  thornedRing2Pad
thornedRingBlue  thornedRingGreen  thornedRingPad  thornedRingRed  thornedRingYellow  throwerFlame
throwerFlame2  trail_fireball  trail_rocket  trail_shadow  trail_shadowHands  trail_spectral
trail_spectralHands  vampdeathsmoke  waterdrip  waterdripregion  waterdripregion1  waterspout
waterspray  waterspurt  whiteMist  wraithRing  yellowMagic  yellowwavybeam
```

## Templates

`addthing` takes any of them. `shapeshift` needs a playable character or a creature, and
`throwgib` is meant for thrown pieces. Templates whose names begin with an underscore only
hold what others have in common and are left out.

### Playable characters (30)

```text
christof  christofmod  erik  lily  mp_christof_da  mp_christof_md  mp_erik  mp_erik_md  mp_gothgirl
mp_gothguy  mp_heavyg_da  mp_heavyg_md  mp_kazi  mp_kazi_md  mp_lily  mp_pink  mp_samuel
mp_samuel_da  mp_serena  mp_tremere  mp_wilhem_da  mp_wilhem_md  mp_zil_md  pink  pink_running
player  samuel  serena  wilhem  wilhemmod
```

### Creatures and people (619)

```text
ahzra  alexandra  allesandro  alligator  alligator_swim  anezka  anezka_evil  anezka_night
anezka_torch  anezkahead  anezkamod  archbishop  ardan  arianna  astralprojection  barkeep_prague
barkeep_vienna  bartender  bat  bat_flying  bill  blackknight  blazej  bobbie  brothelpatron
brujah_da  brujah_md  brujahanc_da  brujahanc_md  brujaheld_da  brujaheld_md  brujahfled_da
brujahfled_md  brujahmeth_da  brujahmeth_md  brujahneo_da  brujahneo_md  businesswoman  caitiff_da
caitiff_md  cappadocian  cappadocian_buried  cappadocian_exhale  cappadocian_female
cappadocian_female2  cappadocian_female_conv1  cappadocian_female_conv2  cappadocian_skeleton
cappadocian_zombu  cappadociananc  cappadocianeld  cappadocianfled  cappadocianmeth  cappadocianneo
cat  civ01oldman  civ01oldman_cheer  civ01oldman_pe  civ01oldman_riot  civ02beggar  civ02beggar_pe
civ02beggar_riot  civ02passedout  civ03merchant1  civ03merchant1_pe  civ03merchant1_riot
civ04merchant2  civ04merchant2_cheer  civ04merchant2_pe  civ04merchant2_riot  civ05prisonerlady
civ05prisonerlady_pe  civ05younglady  civ05younglady_cheer  civ05younglady_nq  civ05younglady_pe
civ05younglady_riot  civ06milkmaid  civ06milkmaid_cheer  civ06milkmaid_pe  civ06milkmaid_riot
civ07drunk  civ07drunk_pe  civ07drunk_riot  civ07drunk_sitting  civ08ragwick  civ08ragwick_hanging
civ08ragwick_riot  civ09monk1  civ09monk1_pe  civ09monk1_riot  civ10monk2  civ10monk2_pe
civ10monk2_riot  civ11female  civ11female_pe  civ11female_riot  civ12male  civ12male_pe
civ12male_riot  convknight  convknight2  convknight3  convknight4  corpse_awaken  corpseactor04
corpseactor17  corpseminion  cosmas  countorsi  crow  dancer  darkhunter  darkteutonicknight_axe
darkteutonicknight_boss  darkteutonicknight_conv  darkteutonicknight_hammer  darkteutonicknight_mace
darkteutonicknight_sword  demonhound  demonhound2  devnull  dominic  ecaterina  eglantine  elemental
emeliagerard  emeliagerardcat  etrius  fatherleopold  fredvarney  gangrel_da  gangrel_md
gangrelanc_da  gangrelanc_md  gangreleld_da  gangreleld_md  gangrelfled_da  gangrelfled_md
gangrelmeth_da  gangrelmeth_md  gangrelneo_da  gangrelneo_md  gargoyle  gargoyle2  gargoyle2_flying
gargoyle_erik  gargoyle_flying  gargoyleardan  garinol  generic_da_magicshop  generic_da_weapshop
generic_md_magicshop  generic_md_weapshop  georgethorne  ghoul1  ghoul1_flamberge  ghoul1_warhammer
ghoulspider  ghoulspiderbaby  giantcobra  giantcobra_stuntdouble  giovanni_assaultrifle
giovanni_bat  giovanni_brassknuckles  giovanni_chaingun  giovanni_chainsaw  giovanni_leadpipe
giovanni_md  giovanni_revolver  giovanni_rocketlaun  giovanni_stakegun  giovannianc_md
giovannield_md  giovannifled_md  giovannimeth_md  giovannineo_md  golem  gothgirl1  gothgirl2
gothgirl3  halfcorpse  hangingvictim1  hangingvictim2  hangingvictim3  hank  heavyg  highwayman
homelesslady  hopper  hopperadv  hopperboss  horse  ilig  interpolagent  interpolagent_okay
johnston  josef  josef_chalice  kazi  kazimod  knightofstjohn  knightofstjohn_pe
knightofstjohn_torch  lasombra_da  lasombra_md  lasombraanc  lasombraanc_da  lasombraeld
lasombraeld_da  lasombrafled  lasombrafled_da  lasombraghoul_battleaxe  lasombraghoul_crossbow
lasombraghoul_falchion  lasombraghoul_greatsword  lasombrameth  lasombrameth_da  lasombraneo_da
lasombraneo_md  lecomte  leosoldier  leosoldier_incinerator  leosoldier_shotgun  leosoldier_sub
leoworker  leoworker_conv1  leoworker_conv2  leoworker_first  leoworker_pistol  leoworker_stake
leoworker_taser  libussa  lonciv1  lonciv2  lonciv3  lucinde  lucretia  luke  lutherblack
malkavian_assaultrifle  malkavian_bat  malkavian_chaingun  malkavian_chainsaw  malkavian_da
malkavian_md  malkavian_rocket  malkaviananc_da  malkaviananc_md  malkavianeld_da  malkavianeld_md
malkavianfled_da  malkavianfled_md  malkavianmeth_da  malkavianmeth_md  malkavianneo_da
malkavianneo_md  maqqabah  melmoth  mendel  mercurio  michaela  mirabilis  mpbrothelpatron
mpbusinesswoman  mpciv01oldman  mpciv02beggar  mpciv02passedout  mpciv03merchant1  mpciv04merchant2
mpciv05younglady  mpciv06milkmaid  mpciv07drunk  mpciv08ragwick  mpciv09monk1  mpciv10monk2
mpciv11female  mpciv12male  mpdancer  mpgothgirl1  mpgothgirl2  mpgothgirl3  mphomelesslady
mplonciv1  mplonciv2  mpnun  mpnyciv2  mporderofhermes  mrschreck  mugger  nosferatu2  nosferatu_da
nosferatu_md  nosferatuanc_da  nosferatuanc_md  nosferatuboss  nosferatueld_da  nosferatueld_md
nosferatufled_da  nosferatufled_da_dagger  nosferatufled_da_halberd  nosferatufled_da_scimitar
nosferatufled_da_sword  nosferatufled_md  nosferatumeth_da  nosferatumeth_md  nosferatuneo_da
nosferatuneo_md  nun  nun_pe  nyciv1  nyciv1_standing  nyciv2  nyciv3  nyciv4  nypd  nypd_rifle
nypd_shotgun  orderofhermes  orderofhermes_pe  orsimod  orvus  orvusbat  otto  ottovan  petalligator
petdarkhunter  petdemonhound  petghoulspider  pethopper  petrat  petskel_sword  petszlachta
petviper  petwolf  petzombu  pink_bar  praguesmithy  praguesoldier  premysl  premysl_conv
premysl_conv2  premysl_conv3  premysl_conv4  premyslconvent  premyslconvent2  premyslconvent3
premyslconvent4  princerudolf  prisonernun  prisonernun_pe  prost1  prost2  prost3  ragwick  rat
rat_small  rat_small_wander  ratadv  ratleader  ratleaderadv  rebecca  rudolfguard  setite_conv1
setite_conv2  setite_da  setite_guardconv1  setite_machete  setite_md  setiteanc_assaultrifle
setiteanc_da  setiteanc_grenadelaun  setiteanc_incinerator  setiteanc_md  setiteeld_da  setiteeld_md
setiteeld_stakegun  setitefled_da  setitefled_md  setitemeth_da  setitemeth_md  setiteneo_da
setiteneo_md  skel_bow  skel_claymore  skel_sword  smashface  sorvena  spidersack  st_alexandra_md
st_allesandro_md  st_anezka_da  st_anezka_evil_da  st_anezka_md  st_anezka_night_da
st_barkeep_prague_da  st_barkeep_vienna_da  st_bartender_md  st_beggar_da  st_blackknight_da
st_bobbie_md  st_brothelpatron  st_businesswoman_md  st_cappadocian_female_da  st_cappadocianmale_da
st_christof_da  st_christof_md  st_corpseminion_da  st_cosmas_da  st_countorsi_da  st_countorsi_md
st_dancer_md  st_drunk_da  st_ecaterina_da  st_emeliagerard_md  st_erik_da  st_erik_md
st_fatherleopold_md  st_female_da  st_fredvarney_md  st_garinol_da  st_georgethorne_md
st_giovanni_md  st_gothgirl1_md  st_gothgirl2_md  st_gothgirl3_md  st_hank_md  st_heavyg_da
st_heavyg_md  st_homelesslady_md  st_interpolagent_md  st_josef_da  st_kazi_da  st_kazi_md
st_knightofstjohn_da  st_lady_md  st_lasombraghoul_da  st_leosoldier_md  st_leoworker_md
st_libussa_da  st_lily_md  st_lonciv1_md  st_lonciv3_md  st_lucretia_md  st_lutherblack_da
st_male_da  st_mendel_da  st_merchant1_da  st_merchant2_da  st_mercurio_da  st_milkmaid_da
st_monk1_da  st_monk2_da  st_mugger_md  st_nosferatu2_da  st_nosferatu_da  st_nosferatu_md
st_nosferatuboss_da  st_nun_da  st_nyciv1_md  st_nypd_md  st_oldman_da  st_orvus_da  st_otto_md
st_pink_md  st_premysl_da  st_ragwick_da  st_redknight_da  st_rudolfguard_da  st_samuel_da
st_samuel_md  st_serena_da  st_setite_da  st_skeleton_da  st_sumner_md  st_teta_da  st_teta_md
st_teutonicknight_da  st_tremere_da  st_tzimisce_da  st_tzimisce_md  st_unorna_da  st_ventrue_md
st_viennaguard_da  st_virstania_da  st_wilhem_da  st_wilhem_md  st_younglady_da  st_zil_da
st_zil_md  st_zombu_da  storyteller  stranger  sumner  szlachta  szlachta2  szlachtaadv
szlachtaboss  szlachtabossadv  szlachtaconvent  szlachtaeating  target  testenemy  teta  tetamod
teutonicknight  toreador_da  toreador_md  toreadoranc_da  toreadoranc_md  toreadoreld_da
toreadoreld_md  toreadorfled_da  toreadorfled_md  toreadormeth_da  toreadormeth_md  toreadorneo_da
toreadorneo_md  traci  tracker_thing_attackable  tremere_black  tremere_da  tremere_md
tremere_purple  tremere_purple_conv  tremere_red  tremere_red_conv  tremereanc_amulet  tremereanc_da
tremereanc_md  tremereeld_da  tremereeld_md  tremerefled_da  tremerefled_md  tremeremeth_amulet
tremeremeth_da  tremeremeth_md  tremereneo_da  tremereneo_md  tzimisce_da  tzimisce_md
tzimisceanc_da  tzimisceanc_md  tzimisceeld_da  tzimisceeld_md  tzimiscefled_da  tzimiscefled_md
tzimiscemeth_da  tzimiscemeth_md  tzimisceneo_da  tzimisceneo_md  udolpho  underprince  unorna
vaclav  ventrue_bat  ventrue_chaingun  ventrue_chainsaw  ventrue_da  ventrue_flamethrower
ventrue_guard  ventrue_leadpipe  ventrue_md  ventrue_pistol  ventrue_shotgun  ventrue_submachinegun
ventrueanc_da  ventrueanc_md  ventrueeld_da  ventrueeld_md  ventruefled_da  ventruefled_md
ventruegoon  ventruemeth_da  ventruemeth_md  ventrueneo_da  ventrueneo_md  viennaguard
viennaguard_falchion  viennaguard_poleaxe  viennaguard_sword  viennaguard_xbow  viennasmithy
viennasmithywheel  viper  viper_emerge  virstania  vozhd  vozhdlesser  vukodlak  vukodlaktransform
warghoul  warghouladv  warghoulvys  werewolf  werewolfblack  werewolfsilvermane  werewolfultimate
werewolfwhite  werewolfwinter  wolf  wolf_black  wolf_grey  wolf_red  wolf_white  wraith
wraith_arise  wraith_entombed  wraithadv  wraithadv_arise  wraithadv_entombed  zil  zilmod  zombu
zombu_headless  zombu_headless_conv  zulo  zulotransform  zulu
```

### Weapons (249)

```text
ahzra_claw  ainkurnsword  argentbaton  assaultrifle  assaultrifle_modified  assaultrifle_sighted
axe  axeexq  axefine  axerusty  axesilver  baseballbat  bastardsword  bastardswordexq
bastardswordfine  bastion  bastionexq  bastionfine  battleaxe  battleaxe2  battleaxeberserker
battleaxeexq  battleaxefine  beserkerfang  bite  bite_ghoulalligator  bite_ghoulspider
bite_ghoulspiderbaby  bite_giantcobra  bite_viper  bite_wolfshape  bite_zulo  bitedisease
bitepoison  bottle_homelesslady  brassknuckles  broadsword  broadsworddread  broadswordexq
broadswordfine  broadswordflame  broadswordholy  broadswordrusty  broadswordsilver  brokenbottle
cane_fatherleopold  chaingun  chaingun_modified  chainsaw  chemgrenade  claw  claw01  claw02  claw03
claw04  claw05  claw_gargoyle  claw_szlachta  claw_szlachta2  claw_tzimisce  claw_vozhd
claw_vozhdlesser  claw_vukodlak  claw_warghouladv  claw_werewolf  claw_werewolfbig  claw_wraith
claymore  claymoredread  claymoreexq  claymorefine  club  club_bobbie  compositebow  compoundbow
compoundbowmag  concgrenade  crossbow  crossbow_inc  crossbow_silver  crossbowmag  crossbowmd
dagger  daggerexq  daggerfine  daggerpoison  daggerrusty  daggersilver  daggerthorns
darkhunter_claw  dirk  dirkexq  dirkfine  dirkpoison  dolorousnail  enemy_claw  evilaxe  falchion
falchiondread  falchionexq  falchionfine  femur  flamberge  flambergedread  flambergeexq
flambergefine  flamethrower  fraggrenade  garouclaw  greatsword  greatsworddread  greatswordexq
greatswordfine  greatswordholy  greekfire  grenadelauncher  gun1hand  gun2hand  halberd  halberdexq
halberdfine  handconrad  holywater  incinerator  ivorybow  lance  lanceexq  lancefine  leadpipe
longbow  longbow_inc  mace  maceexq  macefine  maceholy  machete  magnum  molotovcocktail
morodagger  morodaggerexq  morodaggerfine  morodaggerpoison  napalmbomb  oilstgeorge  phosgrenade
pistol  pistol_dragonsbreath  pistol_first  pistol_modified  pistol_sighted  pitch_fork  poignard
poignardexq  poignardfine  poignardpoison  pointymace  pointymaceexq  pointymacefine  pointymaceholy
poleaxe  poleaxeexq  poleaxefine  punch  punch_elemental  punch_golem  punch_zombu  quarterstaff
rapier  rapier_nh  rapierexq  rapierfine  revolver  revolver_modified  revolver_sighted  rifle
rifle_modified  rifle_sighted  rocketlauncher  sapgloves  satchelcharge  scimitar  scimitarflame
scythe  shortbow  shortbow_inc  shotgun  shotgun12gauge  shotgun_modified  shuriken  spear  spearexq
spearfine  staff_lucretia  staff_virstania  stake  stakegun  submachinegun  submachinegun_modified
taser  throwingknives  tremere_punch  vaclav_claw  warhammer  warhammerberserker  warhammerexq
warhammerfine  waxenpoetica  weap_assaultrifle  weap_chaingun  weap_chainsaw  weap_compoundbow
weap_crossbow  weap_flamethrower  weap_grenadelauncher  weap_holywater_endless  weap_incinerator
weap_lureofflames  weap_pistol  weap_plaguewind  weap_revolver  weap_rifle  weap_rocketlauncher
weap_shotgun  weap_stake  weap_stakegun  weap_submachinegun  weap_szlachtaboss  weap_szlachtabossadv
weap_taser  weapbrush  weapbucket  weapcane  weapcane3  weapcatchheart  weapchalice
weapchaliceempty  weapchaliceshackles  weapcigar  weapcross  weapgoggles  weapheart  weaplocket
weapmug  weaprag  weaprapier_shield  weaptorch  weaptorchsword  weaptransmitter  weapumbrella
```

### Armour, clothes and jewellery (105)

```text
armortshirt  armyhelmet  bandagearmor  blackgloves  bronzearmor  buckler  cavalryshield
cavalryshield_nh  chainmail  chainmail_holy  chainmail_nh  chainmail_unholy  chestplate  cloakshadow
demoshield  flakjacket  footmanshield  footmanshield_nh  fullhelm  fullhelm_cold  fullhelm_elec
fullhelm_fire  fullhelm_holy  fullhelm_sun  fullhelm_unholy  gauntletaccuracy  gauntletdex
gauntletdodge  gauntletfortitude  gauntletpower  gauntlets  gauntlets_cold  gauntlets_fire
gauntlets_grounded  gauntlets_heavy  gauntletsta  gauntletstr  gloves_cold  gloves_fire
gloves_grounded  goggles  greatshield  greatshield_cold  greatshield_elec  greatshield_fire
greatshield_holy  greatshield_sun  greatshield_unholy  halfplate  halfplate_holy  halfplate_nh
halfplate_unholy  heartshield  largeshield  largeshield_nh  leatherclothing  leatherclothing_holy
leatherclothing_unholy  leathergloves  leatherjacket  leathervest  lightballisticvest  lighthelm
lighthelm_cold  lighthelm_elec  lighthelm_fire  lighthelm_holy  lighthelm_sun  lighthelm_unholy
mediumballisticvest  monacleclarity  motorcyclehelmet  neckguard  nomexsuit  normanshield
paddedclothing  platemail  platemail_holy  platemail_nh  platemail_unholy  rags  reienforcedclothing
riotshield  scalemail  scalemail_holy  scalemail_nh  scalemail_unholy  shield  shield_cold
shield_elec  shield_fire  shield_holy  shield_nh  shield_sun  shield_unholy  sirefinger  skullcap
studdedleather  studdedleather_holy  studdedleather_unholy  sunshield  swathelmet  tacticaljacket
tailoredarmor  woodbuckler
```

### Other items (303)

```text
amuletcontrol  amuletdiscipline  amuletint  amuletper  amuletwit  anathemavitae  anezkaletter
anezkaletter_2  arcanulumblue  arcanulumgreen  arcanulumred  ardanmanifest  argentbaton_nh
arrows_01  arrows_05  arrows_10  arrows_20  arrows_inc_01  arrows_inc_05  arrows_inc_10
arrows_inc_20  arrows_magnesium_01  arrows_magnesium_05  arrows_magnesium_10  arrows_magnesium_20
arrows_md_01  arrows_md_05  arrows_md_10  arrows_md_20  assaultrifle_clip_20  assaultrifle_clip_40
bloodnecklace  bloodpact  bloodpalette  bloodpearl  bloodportrait  bloodpouch  bloodring  bloodstone
bolts_01  bolts_05  bolts_10  bolts_20  bolts_inc_01  bolts_inc_05  bolts_inc_10  bolts_inc_20
bolts_magnesium_01  bolts_magnesium_05  bolts_magnesium_10  bolts_magnesium_20  bolts_md_01
bolts_md_05  bolts_md_10  bolts_md_20  bolts_silver_01  bolts_silver_05  bolts_silver_10
bolts_silver_20  bonds  bonekey  book  braceletblood  braceletcontrol  braceletdiscipline  cashuk
cashus  celphone_nh  chaingun_rounds_100  chaingun_rounds_50  cloakshadow_nh  councilproc1
councilproc2  councilproc3  councilproc4  cuthbertletter  devnullradio  diamondbracelet
diamondnecklace  diamonds  discscroll_acidictouch_1  discscroll_atrophy_1
discscroll_auraperception_1  discscroll_awaken_1  discscroll_awe_1  discscroll_beckoning_1
discscroll_blackdeath_1  discscroll_blooddexterity_1  discscroll_bloodhealing_1
discscroll_bloodofpotency_1  discscroll_bloodrage_1  discscroll_bloodstamina_1
discscroll_bloodstrength_1  discscroll_calllightning_1  discscroll_cauldronofblood_1
discscroll_celerity_1  discscroll_cloakofshadows_1  discscroll_cloakthegathering_1
discscroll_command_1  discscroll_darkhunter_1  discscroll_decay_1  discscroll_drawingoutbeast_1
discscroll_dreadgaze_1  discscroll_earthmeld_1  discscroll_entrancement_1  discscroll_eyesofchaos_1
discscroll_eyesofthebeast_1  discscroll_eyesoftheserpent_1  discscroll_feralclaws_1
discscroll_feralwhispers_1  discscroll_fireball_1  discscroll_firestorm_1  discscroll_flamering_1
discscroll_fortitude_1  discscroll_hatchtheviper_1  discscroll_heartofstone_1
discscroll_heightenedsenses_1  discscroll_ignoreflame_1  discscroll_immolate_1  discscroll_majesty_1
discscroll_mesmerize_1  discscroll_mistform_1  discscroll_passion_1  discscroll_plaguewind_1
discscroll_possession_1  discscroll_potence_1  discscroll_prisonofice_1
discscroll_psychicprojection_1  discscroll_quellbeast_1  discscroll_shamblinghordes_1
discscroll_shapeofthebeast_1  discscroll_skinoftheadder_1  discscroll_spiritstouch_1
discscroll_subsumethespirit_1  discscroll_summonelemental_1  discscroll_summonsoul_1
discscroll_theforgetfulmind_1  discscroll_theftofvitae_1  discscroll_thehaunting_1
discscroll_tongueoftheasp_1  discscroll_torch_1  discscroll_turntodust_1  discscroll_vigormortis_1
discscroll_voiceofmadness_1  discscroll_walktheabyss_1  document  dolorousnail_nh  dragonbreath_clip
e3demoquestbook  ecaterinavitae  emeralds  etriusjournal  etriusjournal_nh  flare  flashlight
flashlight_nh  gangreleye  garinoljournal  garinoljournal_nh  giantblood  giovannicodes  goldbag
goldbracelet  goldbullion  goldcoins  goldcoinsstack  goldnecklace  goldwatch  goldwatch_nh
griffinring  handconrad_nh  heartlucretia  heartshield_nh  holycross  holydavid  holystatuette
holystatuette_nh  interpolid  invitationorsi  ironkeylondon  journal  journalmd  lamiaskull
launch_grenades  lecomteletter  ledger  libussareport1  libussareport2  libussareport3
libussareport4  locketstjude  luthershackles  martyrfire  mercurioplot  mercurioplot_nh
monacleclarity_nh  motiondetector_nh  napalm_tank_10  napalm_tank_20  nodfragment  nodfragment_nh
numscroll_flash_1  numscroll_invisibility_1  numscroll_prayer_1  numscroll_truefaith_1
numscroll_truesight_1  orbulain  orsiportrait  pistol_clip  plasmabag  plasmadiseased  potiondisease
potiondisease_nh  potiondiseasemd  potiondiseasemd_nh  potionhealth  potionhealth_nh
potionmajorhealth  potionmana  potionmana_nh  potionminorhealth  potionpoison  potionpoison_nh
potionpoisonmd  potionpoisonmd_nh  power_cel_12  power_cel_24  reliquary  reliquary_ctd
revolver_rounds  rifle_clip_11  rifle_clip_22  ringapp  ringcha  ringchrysostom  ringcontrol
ringdiamond  ringdiscipline  ringgold  ringman  ringonyx  ringsilver  rocket_pack_01  rocket_pack_03
rubies  sapphires  scroll  shem  shotgun_shells_10  shotgun_shells_20  silverbracelet  silvercoins
silvercoinsstack  silvernecklace  silverwatch  skylightkey  socdoc4  socdoc5  socdoc6  socdoc7
socdoc8  socdoc9  stakegun_pack_01  stakegun_pack_05  stakegun_pack_10  stakegun_pack_20
submachinegun_clip_16  submachinegun_clip_32  theloniusjournal  thermaldetector_nh  tomeanimalism
tomeauspex  tomebloodpath  tomecelerity  tomedementation  tomedominate  tomefaith  tomefortitude
tomehandsofdestruction  tomelureofflames  tomemortis  tomenumina  tomeobfuscate  tomeobtenebration
tomepotence  tomepresence  tomeprotean  tomerituals  tomeserpentis  torchu  tremereamulet
tremereamulet_nh  vitae  vitae_nh  vitaeantedeluvian  vitaediseased  vitaeelder  vitaefae
vitaekindred  vitaerat  vitaered  vitaered2  vitaewerewolf
```

### Containers (19)

```text
barrel1_explode  cardboardbox  chest1  chest2  chestfootlocker1  chestfootlocker2  chestsuitcase1
chestsuitcase2  coffincontainer  container_barrel1  container_barrel2  container_chest1
container_chest2  container_fancychest  container_smallchest  fleshchest_md  hazmatdrum_explode
treasurecrate1  treasurecrate2
```

### Projectiles and thrown pieces (148)

```text
ahzra_head  arrow  cappadocian_zombu_head  corpse_awaken_head  corpseminion_head
darkteutonicknight_axe_head  darkteutonicknight_hammer_head  darkteutonicknight_mace_head
darkteutonicknight_sword_head  flaminggib  gib_2_0  gib_2_1  gib_2_2  gib_2_3  gib_3_0  gib_3_1
gib_3_2  gib_3_3  gib_3_4  gib_4_0  gib_4_1  gib_4_10  gib_4_11  gib_4_12  gib_4_2  gib_4_3  gib_4_4
gib_4_5  gib_4_6  gib_4_7  gib_4_8  gib_4_9  gib_5_0  gib_5_1  gib_5_2  gib_5_3
giovanni_assaultrifle_head  giovanni_bat_head  giovanni_brassknuckles_head  giovanni_chaingun_head
giovanni_chainsaw_head  giovanni_leadpipe_head  giovanni_md_head  giovanni_revolver_head
giovanni_rocketlaun_head  giovanni_stakegun_head  giovannianc_md_head  giovannield_md_head
giovannifled_md_head  giovannimeth_md_head  giovannineo_md_head  nosferatu_md_head
nosferatuanc_md_head  nosferatueld_md_head  nosferatufled_da_dagger_head
nosferatufled_da_halberd_head  nosferatufled_da_head  nosferatufled_da_scimitar_head
nosferatufled_da_sword_head  nosferatufled_md_head  nosferatumeth_md_head  nosferatuneo_md_head
petskel_sword_head  petszlachta_head  petzombu_head  proj_12gaugeshot  proj_12gaugeshot_modified
proj_arrow_inc  proj_arrow_ivory  proj_arrowmod  proj_arrowmodfire  proj_boltmod  proj_boltmodfire
proj_bullet  proj_bullet_38cal  proj_bullet_38cal_mod  proj_bullet_45acp  proj_bullet_45acp_mod
proj_bullet_50cal  proj_bullet_50cal_mod  proj_bullet_556mm  proj_bullet_556mm_mod  proj_bullet_9mm
proj_bullet_9mm_dragon  proj_bullet_9mm_mod  proj_bullet_chain  proj_bullet_chain_mod
proj_bullet_modified  proj_fireball  proj_fireball_sec  proj_firestorm  proj_flamethrower
proj_flametrap  proj_generic  proj_grenade  proj_grenadechem  proj_grenadefrag  proj_grenadephos
proj_grenadethrown  proj_holywater  proj_incinerator  proj_knife  proj_molotov  proj_napalm
proj_oilstgeorge  proj_plaguewind0  proj_plaguewind1  proj_plaguewind2  proj_plaguewind3
proj_plaguewind4  proj_rocket  proj_satchel  proj_shuriken  proj_stake  setite_machete_head
setite_md_head  setiteanc_assultrifle_head  setiteanc_greandelaun_head  setiteanc_incinerator_head
setiteanc_md_head  setiteeld_md_head  setiteeld_stakegun_head  setitefled_md_head
setitemeth_md_head  setiteneo_md_head  skel_bow_head  skel_claymore_head  skel_sword_head
szlachta_head  szlachtaadv_head  szlachtaeating_head  tzimisce_da_head  tzimisce_md_head
tzimisceanc_da_head  tzimisceanc_md_head  tzimisceeld_da_head  tzimisceeld_md_head
tzimiscefled_da_head  tzimiscefled_md_head  tzimiscemeth_da_head  tzimiscemeth_md_head
tzimisceneo_da_head  tzimisceneo_md_head  woodgib  xbow_bolt  xbow_bolt_inc  xbow_bolt_silver
zombu_head
```

### Explosions (35)

```text
exp_alpha1  exp_alpha2  exp_alpha3  exp_eyesofthebeast  exp_eyesofthebeast1  exp_eyesofthebeast2
exp_eyesofthebeast3  exp_eyesofthebeast4  exp_fireball  exp_firestorm  exp_flamering
exp_flamethrowerfx  exp_flametrapfx  exp_flash  exp_grenade  exp_hazmat  exp_holywater
exp_incineratorfx  exp_muzzlemagnum  exp_muzzlerifle  exp_muzzlerocketlaun  exp_muzzleshotgun
exp_plaguewind  exp_plaguewind1  exp_plaguewind2  exp_plaguewind3  exp_plaguewind4  exp_rocket
exp_smokepuff  exp_smokepuffs  exp_truefaith  exp_truefaith1  exp_truefaith2  exp_truefaith3
exp_truefaith4
```

### Scenery, lights and effects (873)

```text
activesteam  allesandrochair  allesandrodesk  altar  ammocan1  ammocan1x5  ammocan2  ammocan2x5
ammocan3  ammocan3x3  ankhs2pad  ankhs2padgreen  ankhs2padyellow  ankhspad  ankhspadgreen
ankhspadred  ankhspadyellow  antiquechest1  antiquechest2  antiquechest3  antiquechest4  anvil
apparatuswithcorpse  arcanulumdooreffect  ardanmagic  armordisplay  arrowtrail  backdropssetite
banner_a  banner_b  banner_c  banner_d  barbench  barrel1  barrel1_scr  barrel2  barrel3  bartable
basket1  basket2  basket3  beam  bed1  bed2  bed2_highlight  bed2a  bed2b  bedanezka  bellow  bench1
blackmagic  blood  blood0  bloodanalyzer  blooddrip  bloodmist  bloodpool  bloodstream  bloodtrail
bloodvats  bluediscolaser  blueelecarc  blueelecarcone  blueflame  bluelaser  bluelightning
bluelightningone  bluelightningtwo  bluemagic  bluesparks  boarhead  boat  bonfire  bookstand1
bookstand2  bouy1  boxes1  boxes2  boxes3  boxes4  boxespalettized  boxsingle  brokencoffin
bubblingpotion  bucket1  bucketd1  bucketd2  bucketd3  buslondon  button_switch_medium1
button_switch_medium2  button_switch_small1  button_switch_small2  button_switch_small3
button_switch_small4  cameraclip_region  camouflagenet  candelabra1  candelabra2  candleflame
cardboardboxesflat  cartempty  cartfull  cashregister  celeritytrail  celseparater  cfcolumn1
cfcolumn2  cfcolumn3  cfcolumn4  cfcorpsecolumn1  cfcorpsecolumn2  cfcorpsecolumn3  cfcorpsecolumn4
cfcorpsecolumn5  cfcorpsecolumn6  cfgargoylelight1  cfstalagtite1  cfstalagtite2  cfstalagtite3
cfstalagtite4  chainsaw_nh  chairblue  chairred  chandelier1  chandelier2  chandelier3
chandelier3_lite  chandelier4  chandelierwall1  chartbrain  chartheart  chartmuscle
chrisawakencloseup  chrisawakensheet  chrispillow  chrissheet  cigarsmoke  coatofarms1  coatofarms2
coatofarms3  cobra  cobrainside  cocktailglass  cocktailglass2  coffeetableallesandro  coffeetablesb
coffeetablesl  coffin1  coffin2  coffin2_lid  coffin3  coffin3_lid  coffincrate  cokestack1
cokestack2  cokestack3  cokestack4  compoundbowmag_nh  computerboxlrg  computerboxmed
computerboxsml  corpse2a01  corpse2a02  corpse2a03  corpse2a04  corpse2a05  corpse2a06  corpse2a07
corpse2a08  corpse2a09  corpse2a10  corpse2a11  corpse2a12  corpse2a13  corpse2a14  corpse2a15
corpse2a16  corpse2a17  corpse2a18  corpse2a19  corpse2a20  coveredtable  creepytree  crossbowmag_nh
crossprojectile  crossstand  crusher  cstack1  cstack2  cstack3  cstack4  curiosign  deadfemale
deadhorse  deadmale1  deadmale2  deadmale3  default  devnullrack  dexterity2padblue
dexterity2padgreen  dexterity2padred  dexterity2padyellow  dexteritypadblue  dexteritypadgreen
dexteritypadred  dexteritypadyellow  dirtclump  disciplinetomestand  disciplinetorch  documents2md
documentsmd  door_castle  door_raise1  door_raise1_nhl  door_raise2  door_raise2_nhl
door_raise_huge  drippycandle  drizzle  drugcrate1  drugcrate2  drugcrate3  drugcrate4
drugsuitcase1  drugsuitcase2  dumpster1  dumpster2  dumpster3  dumpster4  dumpster5  dungeon_door
easel  easelempty  electricring  electricring2  elevatordoor  elevatordoor_nh  endtablebarclay
energyring  energyringblue  energyringgreen  energyringred  energyringyellow  examinationtable1
examinationtable2  examinationtable3  execchairsl  execdesksl  exit_message  exit_message_short
explosiontest  filefoldersmd  fire  fireextinguisher1  fireextinguisher2  firespray  firestorm
firewood  firewoodlit  firewoodlit2  firewoodlit3  flag_a  flag_b  flag_c  flag_d  flame
flamecylinder  flamedamage  flamedisc  flamelarge  flameline  flamemedium  flamemediumlarge
flamepad  flamepadblue  flamepadgreen  flamepadred  flamepadyellow  flameringdisc  flamesphere
flametest  flametest2  flamethrower_nh  flametrail  flametrap  flamewave  flashlighteffect  flask1
flask2  flask3  flask3_1  flask4  flask4_1  flask4_2  flesh_iris_door_nh  fluorohalo1  fogstream
footlocker1  footlocker2  footlocker3  forklift1  forklift2  fourstagssign  fourstagssign1
gangreleyeeffect  gargoylesitting  gargoylestanding  gas  gascan  gascanpallet  genericcar1
gfatherclock1  gfatherclock2  gfatherclock3  gfatherclock4  ghost  ghost_tracker  giantmushroom1_lrg
giantmushroom1_med  giantmushroom1_sml  giantmushroom2_lrg  giantmushroom2_med  giantmushroom2_sml
gibflame  glassgib  globe1  globe2  gobletda1  gobletda2  gothstatue1l  gothstatue1r  gothstatue2
greendiscolaser  greenflame  greenfrogsign  greenlaser  greenmagic  greenman  greenmist
grenadeexplosion  grenadelauncher_nh  greysmoke  guillotine  gurney  halo_medium_white
halo_small_orange  halo_small_red  halo_small_white  handsring  handtruck  hangingcage
hausteleporter  havenportal  haybale  hazmatdrum1  hazmatdrum2  hazmatdrum3  hazmatdrum4
hazmatdrum4pallet  hazmatdrum5  hazmatdrum5pallet  hazmatexplosion  hbottles1  hbottles2  hbottles3
hbottles4  headblood  heavyrain  helmetnightstand  highbackchair  highbackchair2  hoe  holyhalfdome
holywaterexplosion  horse_dead  houndsring  hydrant  incendexplosion  incinflame  indoorplantbs
invshockwave  invshockwave_y  ironbench  judascradle  keg  kettle  labcart  labdesklamp1
labdesklamp2  labdesklamp3  labsink  labstool  labwalllight1  labwalllight2  labworkstation1
labworkstation2  lamp1_l  lamp2_l  lamparched_l  lampgeneric  lantern1  lantern1_halo  lantern1_off
lantern2  lantern2_halo  lantern3  lantern3_halo  lantern3_off  lanterngoldenlane
lanterngoldenlane_halo  lanterngoldenlane_off  large_lever1  large_lever2  lightcaged
lightcaged_lit  lightfloodlight  lightfloodlight_lit  lightfluorescent  lightfluorescent_lit
lighthallide  lighthallide_lit  lightningcloud  lightrain  lights_md  liquid  liquorbottle1
liquorbottle2  liquorbottle3  loveseatbarclay  loveseatdevnull  luthershackles_prop  magic
magiccurtain  magictest  magnifyinglamp1  magnifyinglamp2  mailboxlondon  mailboxny  mask1  mask2
mask3  mask4  mask5  mask6  mask7  mask8  metal_swing_2  metal_swing_gate  metalheavy_on_metal
metalheavy_on_metal2  metalheavy_on_stone  metallight_on_metal  metallight_on_stone  microscope
mine_cart  mine_cart_axel  mine_cart_damaged  mine_cart_wheel  moltensplash  moltenspray  mug  mug2
mugda1  mugda2  mugda3  muzzleflash  muzzleflashrifle  muzzleflashshotgun  muzzlemagnum
muzzlerocketlauncher  mysticbadmagic  mysticgoodmagic  mysticidlemagic  neckblood  newspaperrack1
newspaperrack2  noparkingsign  nqstatue  nyccab  nyccab_highlight  nycpolicebarrier  nypdcar
oaktree1  object  oildrum  oillamp  oillamp_halo  openbook  orderhermessign  orsicube  oxygentank1
oxygentank1x6  oxygentank2  oxygentank2x6  pad  padtest  palette1  palette2  palette3  palette4
palette5  palettejack  parkingmeter  pc1  pc1casefullsize  pc1casemidsize  pc2  pc2_highlight
pc2case  pcmonitor  pcmonitor2  pcstripped  pew  pew_trashed  pew_trashed2  pew_trashed3  phblue
phgreen  phonebooth2_ny  phonebooth3_ny  phonebooth_l  phonebooth_ny  phosflare  phpurple  phred
phyellow  phystest  pick  pillory  pinetree  pinetree_snow  pipes1  pipes2  pipes3  pipes4  pitcher1
pitchfork  plaguewind_flash  plaguewind_sec  plaguewind_tri  pointer  policecarlondon  powerwave
protonscreen  proxtrigger128  proxtrigger200  proxtrigger64  purpleflame  purpspikewave  rain
rattymattress  reddiscolaser  redlaser  redmagic  rednoisebeam  redwavybeam  render_region
render_trigger_region  restbed  restcoffin  riflerack  ring  ringofeyesblue  ringofeyesgreen
ringofeyesred  ringofeyesyellow  ringofflames  ringofflames2  ringofserpentsblue
ringofserpentsgreen  ringofserpentsred  ringofserpentsyellow  ringofskullsblue  ringofskullsgreen
ringofskullsred  ringofskullsyellow  ringofwolvesblue  ringofwolvesgreen  ringofwolvesred
ringofwolvesyellow  ringtest  ringtower  ringtowerflame  rocketexplosion  rocketlauncher_nh
rolledcarpet  rosettepad  rosettepadgreen  rosettepadred  rosettepadyellow  sarcophagus
sarcophagus_prague  sarcophagus_vienna  sarcophagusbase  sarcophaguslid  saveankh  saveankh_tall
savecross  saw  sawtoothblue  sawtoothbluered  sawtoothgreen  sawtoothpad  sawtoothyellow  scale
setitecoffinflat  setitecoffinupright  setitepottery1  setitepottery2  setitepottery3
setitepottery4  setitestatue1  setsarcophagus  setstatue  shelfdevnull  shock  shockflame
shockflamegreen  shockrings  shocktest  shockwave  shoppingcartclean  shoppingcarthomeless
shoppingcartthrashed  shovel  shrubsbaldlarge  shrubsbaldmedium  shrubsbaldsmall
shrubsbaldsnowlarge  shrubsbaldsnowmedium  shrubsbaldsnowsmall  sign1  sign2  sign2_exit0
sign2_exit1  sign3  skeleton01  skeleton02  skeleton03  skeleton04  skeleton05  skeleton06
skeleton07  skeleton08  skeleton09  skeleton10  skeleton11  skeleton12  skeleton13  skeleton14
skeleton15  skeleton16  skeleton17  skeleton18  skeleton19  skeleton20  skeleton_0  skeleton_1
skeleton_3  skeleton_4  skeleton_5  skeletonfibula  skeletonleftarm  skeletonpelvis  skeletonribcage
skeletonthighbone  skiff  skull  skullonwallwith5arms  small_lever1  small_lever2  smithybarrel1
smithybarrel2  smithysign  smithysign1  smithytable  smokebeam  smokebeam2  smokeplume  smokepuff
smoketest  snakecauldron  snow  sofa2allesandro  sofaallesandro  sofabarclay  sofachairbarclay
sofachairdevnull  sofachairsl  sofadevnull  sofaset1sb  sofaset2sb  sofaset3sb  sofasl  sparks
sphinxstageprop  spurt  stackedbooks  staghead  stainedglasslampbs  stainedglasslampsb  stakegun_nh
stanchion_l  statueprince  steam  steamblast  steelbookcase  stoker  stoneheavy_on_stone
stoneheavy_on_stone_nhl  stonelight_on_stone  stonelight_on_stone_s  stopsign  streetlight1_l
streetlight2_l  streetlightny  submachinegun_nh  suitofarmor1  suitofarmor2  swirlingskullsblue
swirlingskullsgreen  swirlingskullspad  swirlingskullsred  swirlingskullsyellow  swordrack
syssfx_colddamage  syssfx_electricdamage  syssfx_electricsparks  syssfx_firedamage
syssfx_firedynalight  tablecandlestick  tablejewelry1  tablejewelry2  tapestry1  tapestry2
tapestry3  tapestryassamite  tapestrybrujah  tapestrycappadocian  tapestrygangrel  tapestrylasombra
tapestrymalkavian  tapestrynosferatu  tapestryorderofhermes  tapestryrack  tapestryravnos
tapestrysetite  tapestrytoreador  tapestrytremere  tapestrytzimisce  tapestryventrue
tatteredcurtain  teleporter  tenebraegargoyle  tenebraesculpture  testdoor  testemitter  thinoaktree
thornedring2pad  thornedringblue  thornedringgreen  thornedringpad  thornedringred
thornedringyellow  throwerflame  tire1  tire2  tongs  toolcart  torch1  torch_hand1  torch_skull1
torchflame  torchflame_nosave  torturetable  tracker_thing  tracker_thing_big  tracker_thing_blocker
tracker_thing_laser  tracker_thing_no_sound  tracker_thing_nohilite  tracker_thing_null
tractortrailer  trafficsignal1  trafficsignal1a  trafficsignal2  trail_fireball  trail_shadow
trail_shadowhands  trail_spectral  trail_spectralhands  trashcan  trashcan2  treebaldlarge
treebaldmedium  treebaldsmall  treebaldsnowlarge  treebaldsnowmedium  treebaldsnowsmall
treepinegreenlarge  treepinegreenmedium  treepinegreensmall  treepinesnowlarge  treepinesnowmedium
treepinesnowsmall  treeroot  tremerelamp1  tremerelamp2  tremerelamp3  trigger_region
trigger_region_exit  tripodcandlestick1  triwall_lg  triwall_sm  unornarunestone  vampdeathsmoke
vase1  vase2  vase3  vase4  vault  vukfloor  wagonwheels1  wagonwheels2  wallgib  wallgib1  wallgib2
wallgib3  wallgib4  wallgib5  walllampsbrothel  washstand  washstandanezka  waterdrip
waterdripregion  waterspout  waterspout_weak  waterspray  waterspurt  weapon_trail  weaponscrate1
weaponscrate2  weaponsrack  weaponsrack2  weather_effects  whiskybottle  whitemist  windchimes1
windchimes2  winebottle1  winebottle2  wolfhead  wood_on_stone  wood_swing_heavy1
wood_swing_heavy1_nhl  wood_swing_heavy2  wood_swing_medium1  wood_swing_medium2  wood_swing_small1
wood_swing_small1_nhl  wood_swing_small2  wood_swing_small3  woodendoor  workbench  workbenchsetup
wraithring  x_raybox1  x_raybox2  x_raytable  yellowmagic  yellowwavybeam
```
